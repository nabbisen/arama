/// Look up `key` in the Japanese translation table.
pub(crate) fn get(key: &str) -> Option<&'static str> {
    Some(match key {
        // Settings — tabs
        "settings.tab.general" => "\u{4e00}\u{822c}", // 一般
        "settings.tab.ai" => "AI",
        "settings.tab.filesystem" => {
            "\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{30b7}\u{30b9}\u{30c6}\u{30e0}"
        } // ファイルシステム
        "settings.tab.about" => "\u{6982}\u{8981}", // 概要

        // Settings — General tab
        "settings.general.include_image" => "\u{753b}\u{50cf}", // 画像
        "settings.general.include_video" => "\u{52d5}\u{753b}", // 動画
        "settings.general.sub_dir_depth" => {
            "\u{30b5}\u{30d6}\u{30c7}\u{30a3}\u{30ec}\u{30af}\u{30c8}\u{30ea}\u{6df1}\u{3055}"
        } // サブディレクトリ深さ
        "settings.general.similarity" => "\u{985e}\u{4f3c}\u{5ea6}", // 類似度
        "settings.general.language" => "\u{8a00}\u{8a9e}",      // 言語
        "settings.load_error.title" => {
            "\u{8a2d}\u{5b9a}\u{306e}\u{8aad}\u{307f}\u{8fbc}\u{307f}\u{306b}\u{5931}\u{6557}\u{3057}\u{307e}\u{3057}\u{305f}"
        } // 設定の読み込みに失敗しました
        "settings.load_error.body" => {
            "\u{3053}\u{306e}\u{30bb}\u{30c3}\u{30b7}\u{30e7}\u{30f3}\u{3067}\u{306f}\u{65e2}\u{5b9a}\u{306e}\u{8a2d}\u{5b9a}\u{3092}\u{4f7f}\u{7528}\u{3057}\u{307e}\u{3059}"
        } // このセッションでは既定の設定を使用します
        "settings.save_error.title" => {
            "\u{8a2d}\u{5b9a}\u{306e}\u{4fdd}\u{5b58}\u{306b}\u{5931}\u{6557}\u{3057}\u{307e}\u{3057}\u{305f}"
        } // 設定の保存に失敗しました

        // Settings — AI tab
        "settings.ai.clip_missing" => {
            "\u{753b}\u{50cf}\u{89e3}\u{6790}\u{7528}AI\u{30e2}\u{30c7}\u{30eb}\u{304c}\u{898b}\u{3064}\u{304b}\u{308a}\u{307e}\u{305b}\u{3093}\u{3002}\nhuggingface.co\u{304b}\u{3089}\u{30e2}\u{30c7}\u{30eb}\u{3092}\u{53d6}\u{5f97}\u{3057}\u{307e}\u{3059}\u{3002}\u{30cd}\u{30c3}\u{30c8}\u{30ef}\u{30fc}\u{30af}\u{304c}\u{4f7f}\u{7528}\u{3055}\u{308c}\u{307e}\u{3059}"
        }
        "settings.ai.clip_ready" => {
            "AI\u{30e2}\u{30c7}\u{30eb}\u{306f}\u{4f7f}\u{7528}\u{53ef}\u{80fd}\u{3067}\u{3059}\u{3002}"
        } // AIモデルは使用可能です。
        "settings.ai.clip_load" => "\u{8aad}\u{307f}\u{8fbc}\u{307f}", // 読み込み
        "settings.ai.clip_loading" => "\u{8aad}\u{307f}\u{8fbc}\u{307f}\u{4e2d}...", // 読み込み中...
        "settings.ai.wav2vec2_missing" => {
            "\u{4efb}\u{610f}\u{306e}\u{97f3}\u{58f0}\u{89e3}\u{6790}\u{30e2}\u{30c7}\u{30eb}\u{ff08}Wav2Vec2\u{ff09}\u{304c}\u{30a4}\u{30f3}\u{30b9}\u{30c8}\u{30fc}\u{30eb}\u{3055}\u{308c}\u{3066}\u{3044}\u{307e}\u{305b}\u{3093}\u{3002}"
        }
        "settings.ai.wav2vec2_ready" => {
            "\u{4efb}\u{610f}\u{306e}Wav2Vec2\u{30e2}\u{30c7}\u{30eb}\u{306f}\u{4f7f}\u{7528}\u{53ef}\u{80fd}\u{3067}\u{3059}\u{3002}"
        }
        "settings.ai.wav2vec2_get" => {
            "Wav2Vec2\u{3092}\u{30c0}\u{30a6}\u{30f3}\u{30ed}\u{30fc}\u{30c9}"
        }
        "settings.ai.wav2vec2_downloading" => {
            "Wav2Vec2\u{3092}\u{30c0}\u{30a6}\u{30f3}\u{30ed}\u{30fc}\u{30c9}\u{4e2d}\u{2026}"
        }
        "settings.ai.wav2vec2_error" => {
            "Wav2Vec2\u{306e}\u{30c0}\u{30a6}\u{30f3}\u{30ed}\u{30fc}\u{30c9}\u{306b}\u{5931}\u{6557}\u{3057}\u{307e}\u{3057}\u{305f}"
        }
        "settings.ai.wav2vec2_retry" => {
            "Wav2Vec2\u{306e}\u{30c0}\u{30a6}\u{30f3}\u{30ed}\u{30fc}\u{30c9}\u{3092}\u{518d}\u{8a66}\u{884c}"
        }
        "settings.ai.ffmpeg_ready" => {
            "ffmpeg\u{306f}\u{4f7f}\u{7528}\u{53ef}\u{80fd}\u{3067}\u{3059}\u{3002}"
        } // ffmpegは使用可能です。
        "settings.ai.ffmpeg_checking" => {
            "ffmpeg\u{3068}ffprobe\u{306e}\u{6709}\u{52b9}\u{306a}\u{30da}\u{30a2}\u{3092}\u{78ba}\u{8a8d}\u{4e2d}\u{2026}"
        }
        "settings.ai.ffmpeg_draining" => {
            "\u{524d}\u{306e}FFmpeg\u{78ba}\u{8a8d}\u{306e}\u{505c}\u{6b62}\u{3092}\u{5f85}\u{3063}\u{3066}\u{3044}\u{307e}\u{3059}\u{3002}\u{6700}\u{65b0}\u{306e}\u{78ba}\u{8a8d}\u{306f}\u{81ea}\u{52d5}\u{7684}\u{306b}\u{958b}\u{59cb}\u{3055}\u{308c}\u{307e}\u{3059}\u{3002}"
        }
        "settings.ai.ffmpeg_external" => {
            "\u{52d5}\u{753b}\u{89e3}\u{6790}\u{306b}\u{306f}\u{540c}\u{3058}\u{30d0}\u{30fc}\u{30b8}\u{30e7}\u{30f3}\u{306e}ffmpeg\u{3068}ffprobe\u{304c}\u{5fc5}\u{8981}\u{3067}\u{3059}\u{3002}\u{304a}\u{4f7f}\u{3044}\u{306e}\u{30d7}\u{30e9}\u{30c3}\u{30c8}\u{30d5}\u{30a9}\u{30fc}\u{30e0}\u{7528}\u{306e}\u{4fe1}\u{983c}\u{3067}\u{304d}\u{308b}\u{914d}\u{5e03}\u{5143}\u{304b}\u{3089}\u{30a4}\u{30f3}\u{30b9}\u{30c8}\u{30fc}\u{30eb}\u{3057}\u{3001}\u{518d}\u{78ba}\u{8a8d}\u{3057}\u{3066}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}"
        }
        "settings.ai.ffmpeg_recheck" => "\u{518d}\u{78ba}\u{8a8d}",
        "settings.ai.ffmpeg_select" => {
            "ffmpeg \u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{3092}\u{9078}\u{629e}"
        }
        "settings.ai.ffmpeg_clear" => "\u{81ea}\u{52d5}\u{691c}\u{51fa}\u{3092}\u{4f7f}\u{3046}",
        "settings.ai.ffmpeg_mode_auto" => {
            "\u{691c}\u{51fa}\u{30e2}\u{30fc}\u{30c9}: \u{81ea}\u{52d5}"
        }
        "settings.ai.ffmpeg_mode_selected" => {
            "\u{9078}\u{629e}\u{4e2d}\u{306e}\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}"
        }
        "settings.ai.ffmpeg_candidate_rejected" => {
            "\u{9078}\u{629e}\u{3057}\u{305f}\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{306f}\u{4f7f}\u{7528}\u{3067}\u{304d}\u{307e}\u{305b}\u{3093}"
        }
        "settings.ai.ffmpeg_candidate_checking" => {
            "\u{9078}\u{629e}\u{3057}\u{305f}\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{3092}\u{78ba}\u{8a8d}\u{4e2d}"
        }
        "settings.ai.ffmpeg_invalid_pair" => {
            "\u{540c}\u{3058}\u{30d0}\u{30fc}\u{30b8}\u{30e7}\u{30f3}\u{306e}ffmpeg\u{3068}ffprobe\u{306e}\u{5b9f}\u{884c}\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{3092}\u{3053}\u{306e}\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{306b}\u{7f6e}\u{3044}\u{3066}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}"
        }
        "settings.ai.ffmpeg_probe_timed_out" => {
            "\u{5b9f}\u{884c}\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{306e}\u{30d0}\u{30fc}\u{30b8}\u{30e7}\u{30f3}\u{78ba}\u{8a8d}\u{304c}\u{30bf}\u{30a4}\u{30e0}\u{30a2}\u{30a6}\u{30c8}\u{3057}\u{307e}\u{3057}\u{305f}\u{3002}"
        }
        "settings.ai.ffmpeg_search_limited" => {
            "FFmpeg\u{306e}\u{691c}\u{7d22}\u{3092}\u{5236}\u{9650}\u{6642}\u{9593}\u{5185}\u{306b}\u{5b8c}\u{4e86}\u{3067}\u{304d}\u{307e}\u{305b}\u{3093}\u{3067}\u{3057}\u{305f}\u{3002}"
        }
        "settings.ai.ffmpeg_legacy_excluded" => {
            "\u{3053}\u{306e}\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{306f}arama\u{306e}\u{65e7}\u{7ba1}\u{7406}\u{5834}\u{6240}\u{3067}\u{3059}\u{3002}arama\u{306e}\u{5916}\u{306b}\u{30da}\u{30a2}\u{3092}\u{8a2d}\u{7f6e}\u{3057}\u{3001}\u{305d}\u{306e}\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{3092}\u{9078}\u{629e}\u{3057}\u{3066}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}"
        }
        "settings.ai.ffmpeg_invalid_path" => {
            "\u{6709}\u{52b9}\u{306a}\u{7d76}\u{5bfe}\u{30d1}\u{30b9}\u{306e}\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{3092}\u{9078}\u{629e}\u{3057}\u{3066}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}"
        }
        "settings.ai.ffmpeg_filesystem_unavailable_auto" => {
            "PATH\u{306e}\u{4e00}\u{90e8}\u{3092}\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{30b7}\u{30b9}\u{30c6}\u{30e0}\u{306e}\u{30a8}\u{30e9}\u{30fc}\u{3067}\u{78ba}\u{8a8d}\u{3067}\u{304d}\u{307e}\u{305b}\u{3093}\u{3067}\u{3057}\u{305f}\u{3002}ffmpeg\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{3092}\u{76f4}\u{63a5}\u{9078}\u{629e}\u{3059}\u{308b}\u{304b}\u{3001}\u{518d}\u{5ea6}\u{304a}\u{8a66}\u{3057}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}"
        }
        "settings.ai.ffmpeg_filesystem_unavailable_selected" => {
            "\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{30b7}\u{30b9}\u{30c6}\u{30e0}\u{306e}\u{8b58}\u{5225}\u{60c5}\u{5831}\u{307e}\u{305f}\u{306f}\u{30a2}\u{30af}\u{30bb}\u{30b9}\u{6a29}\u{3092}\u{78ba}\u{8a8d}\u{3067}\u{304d}\u{307e}\u{305b}\u{3093}\u{3067}\u{3057}\u{305f}\u{3002}"
        }

        // Settings — File system tab
        "settings.fs.cache_delete" => "\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{524a}\u{9664}", // キャッシュ削除
        "settings.fs.disk_unavailable" => {
            "\u{30c7}\u{30a3}\u{30b9}\u{30af}\u{5bb9}\u{91cf}\u{3092}\u{53d6}\u{5f97}\u{3067}\u{304d}\u{307e}\u{305b}\u{3093}"
        } // ディスク容量を取得できません
        // T100 (RFC 055 §6 Q5)
        "settings.fs.cache_delete_disabled.indexing" => {
            "\u{30a4}\u{30f3}\u{30c7}\u{30c3}\u{30af}\u{30b9}\u{4f5c}\u{6210}\u{3092}\u{5b9f}\u{884c}\u{4e2d}\u{3067}\u{3059}\u{3002}\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{3092}\u{524a}\u{9664}\u{3059}\u{308b}\u{306b}\u{306f}\u{3001}\u{505c}\u{6b62}\u{3059}\u{308b}\u{304b}\u{5b8c}\u{4e86}\u{3092}\u{5f85}\u{3063}\u{3066}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}"
        } // インデックス作成を実行中です。キャッシュを削除するには、停止するか完了を待ってください。
        "settings.fs.cache_delete_disabled.pruning" => {
            "\u{6574}\u{7406}\u{3092}\u{5b9f}\u{884c}\u{4e2d}\u{3067}\u{3059}\u{3002}"
        } // 整理を実行中です。

        // Confirm dialog (Task 039)
        "confirm.cancel" => "キャンセル",
        "confirm.cache_delete.title" => "キャッシュを削除しますか?",
        "confirm.cache_delete.body" => {
            "キャッシュされたすべてのサムネイルとインデックスデータが完全に削除されます。元のファイルには影響しません。AIモデルは保持されます。この操作は元に戻せません。"
        }
        "confirm.cache_delete.confirm" => "削除",

        // Settings — About tab
        "settings.about.repository" => "\u{30ea}\u{30dd}\u{30b8}\u{30c8}\u{30ea}\u{ff1a}", // リポジトリ：

        // Cache page
        "cache.form.placeholder" => "/path/to/directory\u{2026}",
        "cache.form.button" => {
            "\u{30c7}\u{30a3}\u{30ec}\u{30af}\u{30c8}\u{30ea}\u{3092}\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}"
        } // ディレクトリをキャッシュ
        "cache.filter.placeholder" => {
            "\u{30d1}\u{30b9}\u{3067}\u{30d5}\u{30a3}\u{30eb}\u{30bf}\u{30fc}\u{2026}"
        } // パスでフィルター…
        "cache.column.directory" => "\u{30c7}\u{30a3}\u{30ec}\u{30af}\u{30c8}\u{30ea}", // ディレクトリ
        "cache.column.files" => "\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{6570}", // ファイル数
        "cache.column.size" => "\u{30e1}\u{30c7}\u{30a3}\u{30a2}\u{30b5}\u{30a4}\u{30ba}", // メディアサイズ
        "cache.column.cached_at" => "\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{65e5}\u{6642}", // キャッシュ日時
        "cache.footprint" => "\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{4f7f}\u{7528}\u{91cf}", // キャッシュ使用量
        "cache.footprint.unavailable" => "\u{53d6}\u{5f97}\u{3067}\u{304d}\u{307e}\u{305b}\u{3093}", // 取得できません
        "cache.load_error" => {
            "\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{30da}\u{30fc}\u{30b8}\u{306e}\u{518d}\u{8aad}\u{307f}\u{8fbc}\u{307f}\u{306b}\u{5931}\u{6557}\u{3057}\u{307e}\u{3057}\u{305f}"
        } // キャッシュページの再読み込みに失敗しました
        "cache.load_error.stale" => {
            "\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{30da}\u{30fc}\u{30b8}\u{306e}\u{518d}\u{8aad}\u{307f}\u{8fbc}\u{307f}\u{306b}\u{5931}\u{6557}\u{3057}\u{307e}\u{3057}\u{305f}\u{3002}\u{53e4}\u{3044}\u{30c7}\u{30fc}\u{30bf}\u{3092}\u{8868}\u{793a}\u{3057}\u{3066}\u{3044}\u{307e}\u{3059}"
        } // キャッシュページの再読み込みに失敗しました。古いデータを表示しています
        "cache.prune.placeholder" => "\u{76ee}\u{6a19}", // 目標
        "cache.prune.unit_mib" => "MiB",
        "cache.prune.button" => "\u{524a}\u{6e1b}", // 削減
        "cache.prune.done" => "\u{524a}\u{6e1b}\u{3057}\u{307e}\u{3057}\u{305f}", // 削減しました
        "cache.prune.partial" => {
            "\u{524a}\u{6e1b}\u{3057}\u{307e}\u{3057}\u{305f}\u{304c}\u{76ee}\u{6a19}\u{306b}\u{9054}\u{3057}\u{307e}\u{305b}\u{3093}"
        } // 削減しましたが目標に達しません
        "cache.prune.entries" => "\u{4ef6}",        // 件
        "cache.prune.unreclaimable" => "\u{56de}\u{53ce}\u{5bfe}\u{8c61}\u{5916}", // 回収対象外
        "cache.row.caching" => "\u{23f3} \u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{4e2d}\u{2026}", // ⏳ キャッシュ中…
        "cache.row.stop" => "\u{505c}\u{6b62}", // 停止
        "cache.empty" => {
            "\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{3055}\u{308c}\u{305f}\u{30c7}\u{30a3}\u{30ec}\u{30af}\u{30c8}\u{30ea}\u{306f}\u{3042}\u{308a}\u{307e}\u{305b}\u{3093}\u{3002}"
        } // キャッシュされたディレクトリはありません。
        "cache.no_match" => "\u{4e00}\u{81f4}\u{306a}\u{3057}\u{3002}", // 一致なし。
        "cache.summary.directories" => "\u{30c7}\u{30a3}\u{30ec}\u{30af}\u{30c8}\u{30ea}", // ディレクトリ
        "cache.summary.files" => "\u{30d5}\u{30a1}\u{30a4}\u{30eb}", // ファイル
        "cache.summary.total" => "\u{30e1}\u{30c7}\u{30a3}\u{30a2}\u{5408}\u{8a08}", // メディア合計
        "cache.time.just_now" => "\u{305f}\u{3063}\u{305f}\u{4eca}", // たった今
        "cache.time.ago" => "\u{524d}",                              // 前
        "cache.time.minute" => "\u{5206}",                           // 分
        "cache.time.minutes" => "\u{5206}",                          // 分
        "cache.time.hour" => "\u{6642}\u{9593}",                     // 時間
        "cache.time.hours" => "\u{6642}\u{9593}",                    // 時間
        "cache.time.day" => "\u{65e5}",                              // 日
        "cache.time.days" => "\u{65e5}",                             // 日
        "cache.time.month" => "\u{304b}\u{6708}",                    // か月
        "cache.time.months" => "\u{304b}\u{6708}",                   // か月
        "cache.time.year" => "\u{5e74}",                             // 年
        "cache.time.years" => "\u{5e74}",                            // 年
        // T100 (RFC 055 §6 Q5)
        "cache.waiting_for_indexing.after_delete" => "キャッシュの削除が完了するのを待っています。",
        "cache.waiting_for_indexing.after_prune" => "キャッシュの整理が完了するのを待っています。",

        // Aside tree toggle
        "aside.toggle.open" => "フォルダーツリーを開く", // フォルダーツリーを開く
        "aside.toggle.close" => "フォルダーツリーを閉じる", // フォルダーツリーを閉じる
        // Nav rail tooltips
        "nav.explorer" => "\u{30a8}\u{30af}\u{30b9}\u{30d7}\u{30ed}\u{30fc}\u{30e9}\u{30fc}", // エクスプローラー
        "nav.cache" => "\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}", // キャッシュ
        "nav.settings" => "\u{8a2d}\u{5b9a}",                      // 設定

        // Footer (RFC 044 §3.1)
        "footer.f6_hint" => "F6 でパネルを切り替え",
        // Footer (Task 031)
        "footer.thumbnail_size" => "サムネイルサイズ",
        "footer.files_count" => "ファイル",
        "footer.dirs_scanned" => "ディレクトリをスキャン済み",

        // Setup wizard
        "setup.download" => "\u{30c0}\u{30a6}\u{30f3}\u{30ed}\u{30fc}\u{30c9}", // ダウンロード
        "setup.skip" => "\u{30b9}\u{30ad}\u{30c3}\u{30d7}",                     // スキップ
        // {mb}: `arama_i18n::t_with` に置換される（Task 041）。
        "setup.no_space" => {
            "ダウンロードに十分なディスク空き容量がありません。少なくとも{mb} MBが必要です。"
        }
        "setup.item.clip" => {
            "\u{753b}\u{50cf}\u{89e3}\u{6790}AI\u{30e2}\u{30c7}\u{30eb}\u{ff08}CLIP\u{ff09}"
        } // 画像解析AIモデル（CLIP）
        "setup.item.wav2vec2" => {
            "\u{97f3}\u{58f0}\u{89e3}\u{6790}AI\u{30e2}\u{30c7}\u{30eb}\u{ff08}wav2vec2\u{ff09}"
        } // 音声解析AIモデル（wav2vec2）
        "setup.item.ffmpeg" => {
            "\u{52d5}\u{753b}\u{51e6}\u{7406}\u{30bd}\u{30d5}\u{30c8}\u{ff08}ffmpeg\u{ff09}"
        } // 動画処理ソフト（ffmpeg）
        "setup.item.size_unknown" => "\u{ff08}\u{4e0d}\u{660e}\u{ff09}", // （不明）
        "setup.status.missing" => "\u{672a}\u{53d6}\u{5f97}",            // 未取得
        "setup.status.checking" => "\u{78ba}\u{8a8d}\u{4e2d}\u{2026}",
        "setup.status.ffmpeg_worker_draining" => {
            "\u{524d}\u{306e}FFmpeg\u{78ba}\u{8a8d}\u{306e}\u{505c}\u{6b62}\u{5f85}\u{3061}\u{2026}"
        }
        "setup.status.external_required" => {
            "\u{5916}\u{90e8}\u{30a4}\u{30f3}\u{30b9}\u{30c8}\u{30fc}\u{30eb}\u{304c}\u{5fc5}\u{8981}"
        }
        "setup.status.downloading" => "\u{30c0}\u{30a6}\u{30f3}\u{30ed}\u{30fc}\u{30c9}\u{4e2d}...", // ダウンロード中...
        "setup.status.ready" => "\u{4f7f}\u{7528}\u{53ef}\u{80fd}", // 使用可能
        "setup.status.error" => "\u{30a8}\u{30e9}\u{30fc}",         // エラー
        "setup.not_ready" => "\u{672a}\u{6e96}\u{5099}\u{ff1a}",    // 未準備：
        "setup.ready" => "\u{6e96}\u{5099}\u{6e08}\u{307f}\u{ff1a}", // 準備済み：
        "setup.download_into" => {
            "AI\u{30e2}\u{30c7}\u{30eb}\u{306e}\u{30c0}\u{30a6}\u{30f3}\u{30ed}\u{30fc}\u{30c9}\u{5148}\u{ff1a}" // AIモデルのダウンロード先：
        }
        "setup.disk_space" => "\u{30c7}\u{30a3}\u{30b9}\u{30af}\u{5bb9}\u{91cf}", // ディスク容量
        "setup.disk_gb_avail" => "GB \u{7a7a}\u{304d}",                           // GB 空き
        "setup.disk_gb_total" => "GB \u{5408}\u{8a08}",                           // GB 合計
        "setup.ffmpeg.external_help" => {
            "\u{304a}\u{4f7f}\u{3044}\u{306e}\u{30d7}\u{30e9}\u{30c3}\u{30c8}\u{30d5}\u{30a9}\u{30fc}\u{30e0}\u{7528}\u{306e}\u{4fe1}\u{983c}\u{3067}\u{304d}\u{308b}\u{914d}\u{5e03}\u{5143}\u{304b}\u{3089}\u{3001}\u{540c}\u{3058}\u{30d0}\u{30fc}\u{30b8}\u{30e7}\u{30f3}\u{306e}ffmpeg\u{3068}ffprobe\u{3092}\u{30a4}\u{30f3}\u{30b9}\u{30c8}\u{30fc}\u{30eb}\u{3057}\u{3001}\u{518d}\u{78ba}\u{8a8d}\u{3057}\u{3066}\u{304f}\u{3060}\u{3055}\u{3044}\u{3002}\u{753b}\u{50cf}\u{306e}\u{307f}\u{306e}\u{5229}\u{7528}\u{306f}\u{305d}\u{306e}\u{307e}\u{307e}\u{7d9a}\u{884c}\u{3067}\u{304d}\u{307e}\u{3059}\u{3002}"
        }
        "setup.ffmpeg.recheck" => "\u{518d}\u{78ba}\u{8a8d}",
        "setup.ffmpeg.select" => {
            "ffmpeg \u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}\u{3092}\u{9078}\u{629e}"
        }

        // Similarity dialogs (shared: similar-pairs and focus)
        "similarity.read_error" => {
            "\u{4e00}\u{90e8}\u{306e}\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{3092}\u{8aad}\u{307f}\u{8fbc}\u{3081}\u{307e}\u{305b}\u{3093}\u{3067}\u{3057}\u{305f}\u{3002}\u{7d50}\u{679c}\u{304c}\u{4e0d}\u{5b8c}\u{5168}\u{306a}\u{5834}\u{5408}\u{304c}\u{3042}\u{308a}\u{307e}\u{3059}\u{3002}"
        } // 一部のファイルを読み込めませんでした。結果が不完全な場合があります。
        "similarity.nothing_indexed" => {
            "\u{307e}\u{3060}\u{4f55}\u{3082}\u{30a4}\u{30f3}\u{30c7}\u{30c3}\u{30af}\u{30b9}\u{3055}\u{308c}\u{3066}\u{3044}\u{307e}\u{305b}\u{3093}\u{3002}"
        } // まだ何もインデックスされていません。
        "similarity.no_results" => {
            "\u{985e}\u{4f3c}\u{3059}\u{308b}\u{9805}\u{76ee}\u{304c}\u{898b}\u{3064}\u{304b}\u{308a}\u{307e}\u{305b}\u{3093}\u{3067}\u{3057}\u{305f}\u{3002}"
        } // 類似する項目が見つかりませんでした。
        "similarity.video_unavailable" => {
            "ffmpeg/ffprobe\u{306e}\u{30da}\u{30a2}\u{304c}\u{898b}\u{3064}\u{304b}\u{3089}\u{306a}\u{304b}\u{3063}\u{305f}\u{305f}\u{3081}\u{3001}\u{52d5}\u{753b}\u{306e}\u{6bd4}\u{8f03}\u{306f}\u{5b9f}\u{884c}\u{3055}\u{308c}\u{307e}\u{305b}\u{3093}\u{3067}\u{3057}\u{305f}\u{3002}"
        } // ffmpeg/ffprobeのペアが見つからなかったため、動画の比較は実行されませんでした。
        "similarity.scanning" => "類似ペアを検索しています…",
        "similarity.scan_progress" => "{total}件中{compared}件を比較しています…",
        "similarity.pairs_truncated" => {
            "最も類似する{retained}件を表示しています（全{total}件中）。"
        }

        // Focus dialog
        "focus.strategy" => {
            "\u{30ad}\u{30e3}\u{30c3}\u{30b7}\u{30e5}\u{691c}\u{7d22}\u{7bc4}\u{56f2}"
        } // キャッシュ検索範囲
        "focus.close" => "\u{9589}\u{3058}\u{308b}", // 閉じる

        // T110 (handoff §6.6): see `en.rs`'s own comment for this group.
        "preview.compact.unavailable" => "プレビューなし",
        "preview.full.loading" => "読み込み中…",
        "preview.full.missing" => {
            "このファイルが見つかりません。移動または削除された可能性があります。"
        }
        "preview.full.unreadable" => {
            "このファイルを読み込めません。開く権限がない可能性があります。"
        }
        "preview.full.not_an_image" => {
            "このファイルは表示できません。破損しているか、arama が表示できない形式の可能性があります。"
        }
        "preview.full.too_large" => "この画像は大きすぎるため、ここでは表示できません。",
        "preview.full.video" => {
            "ここでは動画を再生しません。再生するには既定のアプリで開いてください。"
        }

        // Header
        "header.folder" => "\u{30d5}\u{30a9}\u{30eb}\u{30c0}\u{30fc}", // フォルダー
        "header.dir_nav.folder_select_title" => "フォルダーを選択",
        "header.similarity_pairs" => "類似ペア",
        "header.similarity_pairs.unavailable" => "インデックス作成が終わると使えます",

        // Gallery
        "gallery.empty" => {
            "\u{8868}\u{793a}\u{3059}\u{308b}\u{30d5}\u{30a1}\u{30a4}\u{30eb}\u{304c}\u{3042}\u{308a}\u{307e}\u{305b}\u{3093}\u{3002}"
        } // 表示するファイルがありません。

        // Gallery filter
        "gallery.filter.placeholder" => "ファイル名でフィルター…",
        "gallery.filter.clear" => "✕",
        "gallery.filter.count_of" => "件中",

        // Theme selector (RFC 011)
        "settings.general.theme" => "テーマ",
        "settings.general.theme.light" => "ライト",
        "settings.general.theme.dark" => "ダーク",
        "settings.general.theme.hc_light" => "ハイコントラスト（明）",
        "settings.general.theme.hc_dark" => "ハイコントラスト（暗）",
        "settings.general.theme.hc_note" => {
            "ハイコントラストは標準ウィジェットの基本色にも反映されます。arama 独自のコントロールには完全なハイコントラストパレットが適用されます。"
        }

        // Text size selector (RFC 052 §2)
        "settings.general.text_size" => "文字サイズ",
        "settings.general.text_size.default" => "デフォルト",
        "settings.general.text_size.large" => "大",
        "settings.general.text_size.larger" => "特大",
        "settings.general.text_size.restart_notice" => {
            "文字サイズはaramaの再起動後に反映されます。"
        }

        // Startup
        "startup.fatal_error.title" => "aramaを起動できませんでした",
        "startup.fatal_error.body" => {
            "設定・モデル・キャッシュを保存する場所を作成できず、何も保存できません。aramaのデータディレクトリへの書き込み権限を確認し、再起動してください。"
        }
        "startup.root_dir_unavailable.title" => "起動時のフォルダーを開けません",
        "startup.root_dir_unavailable.body" => {
            "保存されたフォルダーを開けません。別のフォルダーを選択するとインデックス作成を開始できます"
        }
        "startup.root_scan_warning.title" => "フォルダーのスキャンが一部失敗しました",
        "startup.root_scan_warning.body" => "起動時に一部のフォルダーを読み取れませんでした",
        "startup.scan_errors_total" => "スキャンエラー合計 {count} 件",

        // Startup — fatal data-location failures (Task 034)
        "startup.location_error.settings_resolve" => "設定の保存場所を解決できませんでした",
        "startup.location_error.settings_create" => "設定の保存場所を作成できませんでした",
        "startup.location_error.data_resolve" => "データの保存場所を解決できませんでした",
        "startup.location_error.data_create" => "データの保存場所を作成できませんでした",
        "startup.location_error.cache_resolve" => "キャッシュの保存場所を解決できませんでした",
        "startup.location_error.cache_create" => "キャッシュの保存場所を作成できませんでした",

        // Notices (Task 034)
        "notice.settings_migration_failed.title" => "設定の移行に失敗しました",
        "notice.settings_migration_failed.write_error.body" => {
            "旧設定ファイルが見つかりましたが、新しい保存先（{path}）へ書き込めませんでした: {err}。デフォルト設定で開始します。旧設定ファイルはそのまま残されています。"
        }
        "notice.settings_migration_failed.read_error.body" => {
            "旧設定ファイルが見つかりましたが、読み込めませんでした: {err}。デフォルト設定で開始します。旧ファイルはそのまま残されています。"
        }
        "notice.data_migration_failed.title" => "データの移行に失敗しました",
        "notice.cache_migration_failed.title" => "キャッシュの移行に失敗しました",
        "notice.migration_failed.body" => {
            "旧保存先に{kind}が見つかりましたが、新しい保存先（{new}）へ移動できませんでした: {err}（旧保存先: {legacy}）。新しい保存先で新規に開始します。旧{kind}はそのまま残っており、手動で移動できます。"
        }
        "notice.migration.kind_data" => "データ",
        "notice.migration.kind_cache" => "キャッシュ",
        "notice.setup_init_failed.title" => "セットアップの初期化に失敗しました",
        "notice.setup_init_failed.body" => "セットアップウィザードを初期化できませんでした",

        // Toasts (Task 034)
        "toast.ffmpeg_settings.title" => "FFmpeg 設定",
        "toast.ffmpeg_settings.folder_unsafe.body" => {
            "選択したフォルダーを安全に保存できません。有効な絶対パスのフォルダーを選択してください。"
        }
        "toast.ffmpeg_settings.auto_save_failed.body" => "自動検出の設定を保存できませんでした。",
        "toast.ffmpeg_settings.validated_save_failed.body" => {
            "検証済みの FFmpeg フォルダーを保存できませんでした。"
        }
        "toast.ffmpeg_settings.worker_stopped.body" => {
            "FFmpeg の検証処理が予期せず停止しました。設定を再確認してください。"
        }
        "toast.similarity_pairs.title" => "類似ペア",
        "toast.similarity_pairs.select_dir_first.body" => "先にディレクトリを選択してください。",
        "toast.cache_error.title" => "キャッシュエラー",
        "toast.cache_reload_failed.title" => "キャッシュの再読み込みに失敗しました",
        "toast.cache_reload_failed.image_reader.body" => "画像キャッシュを開けませんでした",
        "toast.cache_reload_failed.video_reader.body" => "動画キャッシュを開けませんでした",
        "toast.cache_reload_failed.storage_path.body" => {
            "キャッシュの保存場所を解決できませんでした"
        }
        "toast.indexing_unavailable.title" => "インデックスを実行できません",
        "toast.indexing_unavailable.storage_path.body" => {
            "キャッシュの保存場所を解決できませんでした"
        }
        "toast.indexing_unavailable.writer.body" => "キャッシュを書き込み用に開けませんでした",
        "toast.indexed_with_warnings.title" => "警告付きでインデックスしました",
        "toast.embedding_error.title" => "埋め込みエラー",
        "toast.embedding_error.body" => "埋め込みを計算できませんでした",
        "toast.cache_clear_failed.title" => "キャッシュの削除に失敗しました",
        "toast.cache_prune_complete.title" => "キャッシュの整理が完了しました",
        "toast.cache_prune_complete.body" => {
            "{count} 件のエントリを削除しました。キャッシュの使用容量は現在 {size} です。"
        }
        "toast.cache_prune_partial.title" => "キャッシュの整理が一部完了しました",
        "toast.cache_prune_partial.body" => {
            "{count} 件のエントリを削除しました。{size} は回収対象外として残っています。"
        }
        "toast.cache_prune_failed.title" => "キャッシュの整理に失敗しました",
        // Task 039
        "toast.cache_delete_complete.title" => "キャッシュを削除しました",
        "toast.cache_delete_complete.body" => {
            "キャッシュされたすべてのサムネイルとインデックスデータが削除されました。"
        }
        "toast.cache_delete_failed.title" => "キャッシュの削除に失敗しました",
        // T100 (RFC 055 §6 Q5, handoff §6.4) / review 201 R3: one
        // complete sentence per cause (its own dedicated key), never a
        // fragment substituted into a placeholder.
        "toast.cache_delete_refused.title" => "キャッシュは削除されませんでした",
        "toast.cache_delete_refused.body.indexing" => {
            "キャッシュは削除されませんでした（インデックス作成が先に開始されたため）。"
        }
        "toast.cache_delete_refused.body.pruning" => {
            "キャッシュは削除されませんでした（整理が先に開始されたため）。"
        }
        "toast.cache_delete_refused.body.deleting" => {
            "キャッシュは削除されませんでした（削除を実行中です）。"
        }
        "toast.cache_prune_refused.title" => "キャッシュは整理されませんでした",
        "toast.cache_prune_refused.body.indexing" => {
            "キャッシュは整理されませんでした（インデックス作成が先に開始されたため）。"
        }
        "toast.cache_prune_refused.body.deleting" => {
            "キャッシュは整理されませんでした（削除を実行中です）。"
        }
        "toast.cache_prune_refused.body.pruning" => {
            "キャッシュは整理されませんでした（整理を実行中です）。"
        }
        "toast.invalid_directory.title" => "無効なディレクトリ",
        "toast.invalid_directory.body" => "存在しないディレクトリです",

        // Cache indexing summary (Task 034)
        "cache.summary_report.files_skipped" => "件のファイルをスキップしました",
        "cache.summary_report.cache_writes_failed" => "件のキャッシュ書き込みに失敗しました",
        "cache.summary_report.files_indexed" => "件のファイルをインデックスしました",

        // Settings errors (Task 034)
        "settings.error.io" => "I/O エラー",
        "settings.error.serialize" => "JSON シリアライズエラー",
        "settings.error.deserialize" => "JSON デシリアライズエラー",
        "settings.error.invalid_path_component" => "無効な設定パスの構成要素です",
        "settings.error.platform" => "設定のプラットフォームエラー",
        "settings.error.generic" => "設定エラー",

        // Context menu (Task 034)
        "context_menu.open_with_default" => "既定のアプリで開く",
        "context_menu.file_manager" => "ファイルマネージャー",

        _ => return None,
    })
}
