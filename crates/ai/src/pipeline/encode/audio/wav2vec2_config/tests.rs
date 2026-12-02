use super::*;

/// The pinned wav2vec2-base-960h model's real `conv_kernel`/
/// `conv_stride` (confirmed against its own `config.json` in review
/// 137 §4) fold back to exactly 400 samples - 25 ms at 16 kHz.
#[test]
fn min_conv_input_len_matches_the_real_pinned_model_architecture() {
    let config = Wav2vec2Config {
        conv_bias: false,
        conv_dim: vec![512; 7],
        conv_kernel: vec![10, 3, 3, 3, 3, 2, 2],
        conv_stride: vec![5, 2, 2, 2, 2, 2, 2],
        hidden_size: 768,
        feat_extract_norm: "group".to_owned(),
    };
    assert_eq!(config.min_conv_input_len(), 400);
}

#[test]
fn min_conv_input_len_for_a_single_layer_is_just_its_kernel() {
    let config = Wav2vec2Config {
        conv_bias: false,
        conv_dim: vec![2],
        conv_kernel: vec![3],
        conv_stride: vec![1],
        hidden_size: 2,
        feat_extract_norm: "group".to_owned(),
    };
    assert_eq!(config.min_conv_input_len(), 3);
}
