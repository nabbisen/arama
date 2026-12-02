use candle_core::{Module, Tensor};
use candle_nn::{Conv1dConfig, GroupNorm, VarBuilder, conv1d_no_bias, group_norm};

use super::super::wav2vec2_config::Wav2vec2Config;

/// PyTorch's `nn.GroupNorm` default `eps` - HF's `Wav2Vec2GroupNormConvLayer`
/// constructs its `GroupNorm` without overriding it. Not the same field as
/// `config.json`'s `layer_norm_eps` (`1e-05`, coincidentally close): that
/// one belongs to the transformer's `LayerNorm`, a different layer this
/// crate does not implement.
const GROUP_NORM_EPS: f64 = 1e-5;

/// Feature extractor with 7 convolution layers.
pub struct FeatureExtractor {
    conv_layers: Vec<candle_nn::Conv1d>,
    /// Task 042 (audit A2): only present, and only ever applied to conv
    /// layer 0's output, when `feat_extract_norm` is `"group"` - the
    /// pinned model's own `config.json` value. HF's
    /// `Wav2Vec2GroupNormConvLayer` is `conv -> GroupNorm -> activation`,
    /// on layer 0 only; layers 1..N stay `conv -> activation`.
    conv0_group_norm: Option<GroupNorm>,
}

impl FeatureExtractor {
    pub fn load(vb: VarBuilder, config: &Wav2vec2Config) -> anyhow::Result<Self> {
        let mut conv_layers = Vec::new();
        let vb = vb.pp("conv_layers");

        let mut in_c = 1;
        for i in 0..config.conv_dim.len() {
            let cfg = Conv1dConfig {
                stride: config.conv_stride[i],
                ..Default::default()
            };

            // Use this path when config.conv_bias is false.
            let conv = if !config.conv_bias {
                // Load a convolution layer without bias.
                conv1d_no_bias(
                    in_c,
                    config.conv_dim[i],
                    config.conv_kernel[i],
                    cfg,
                    vb.pp(i).pp("conv"),
                )?
            } else {
                // Load a biased convolution layer when required by the config.
                candle_nn::conv1d(
                    in_c,
                    config.conv_dim[i],
                    config.conv_kernel[i],
                    cfg,
                    vb.pp(i).pp("conv"),
                )?
            };

            conv_layers.push(conv);
            in_c = config.conv_dim[i];
        }

        // Task 042 (audit A2): `wav2vec2.feature_extractor.conv_layers.0.layer_norm.{weight,bias}`
        // are real, present tensors in the shipped weights - confirmed
        // directly against the file's own header, not assumed. Confirm
        // the config's own claim about which mode this is rather than
        // silently assuming "group" - a config drift here should fail
        // loudly, not train wrongly-composed features.
        let conv0_group_norm = match config.feat_extract_norm.as_str() {
            "group" => {
                let dim = config.conv_dim[0];
                Some(group_norm(
                    dim,
                    dim,
                    GROUP_NORM_EPS,
                    vb.pp(0).pp("layer_norm"),
                )?)
            }
            other => {
                anyhow::bail!(
                    "unsupported feat_extract_norm {other:?} - arama's pinned wav2vec2-base-960h config declares \"group\", and only that mode is implemented"
                );
            }
        };

        Ok(Self {
            conv_layers,
            conv0_group_norm,
        })
    }

    pub fn forward(&self, x: &Tensor) -> anyhow::Result<Tensor> {
        let mut x = x.clone();
        for (i, conv) in self.conv_layers.iter().enumerate() {
            x = conv.forward(&x)?;
            if i == 0
                && let Some(norm) = &self.conv0_group_norm
            {
                x = norm.forward(&x)?;
            }
            x = x.gelu()?;
        }
        Ok(x)
    }
}

#[cfg(test)]
mod tests;
