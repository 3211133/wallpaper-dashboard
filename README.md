# Wallpaper Dashboard

Windows用の壁紙ダッシュボードです。Rust標準ライブラリだけで、編集可能なXMLレイアウトと設定・JSONデータからBMPを生成します。

## はじめに

```powershell
cargo build --release --offline
cargo run --release --offline -- init
cargo run --release --offline -- compile-layout
cargo run --release --offline -- render
```

`wallpaper.bmp` を確認してから、壁紙として使う場合は次を実行します。

```powershell
cargo run --release --offline -- update
```

## 自動更新

一度だけ次を実行すると、現在のユーザー向けにWindowsタスクスケジューラへ登録します。既定では1分ごとに更新し、周期を変える場合は `--interval-minutes` を指定します。

```powershell
cargo run --release --offline -- install-schedule
cargo run --release --offline -- schedule-status
```

登録後は指定周期の初回実行後、同じ間隔で自動更新します。スリープ中に逃した実行は復帰後に補い、PCは起こしません。定期実行はウィンドウ非表示で起動するため、黒いコンソール画面は表示されません。手動CLIの標準出力・標準エラーは変わりません。解除するときは次を実行します。

```powershell
cargo run --release --offline -- remove-schedule
```

タスクは登録時に使ったリリース実行ファイルと作業フォルダーを参照します。登録後はこのフォルダーや `target/release/wallpaper-dashboard.exe` を移動・削除しないでください。実行結果は `logs/wallpaper-dashboard.jsonl` で確認できます。

レイアウトは `<row>` / `<column>` の入れ子と `weight` の比率で書きます（例：上から 1:2:1:2）。XMLを編集したら `render --layout layouts/calendar-dashboard.xml --output target/preview.bmp` で確認し、`compile-layout` で確定します。普段の `render` / `update` と定期タスクは、確定版の `layouts/calendar-dashboard.compiled.xml` を読みます。文法は [docs/layout-source-v2.md](docs/layout-source-v2.md) を参照してください。

JSONのカレンダーサンプルを表示する場合は次を実行します。

```powershell
cargo run --release --offline -- render --data examples/calendar-dashboard-data-v2.json
```

JSON v1の互換入力は [docs/data-input-v1.md](docs/data-input-v1.md)、カレンダー画面のJSON v2は [docs/calendar-data-v2.md](docs/calendar-data-v2.md) を参照してください。データ供給元とJSON readerの境界は [docs/data-provider-v1.md](docs/data-provider-v1.md)、天気・ニュースの日次取得は [docs/weather-news-refresh-v1.md](docs/weather-news-refresh-v1.md) を参照してください。`refresh-data` と日次タスク管理コマンドを実装済みです。東京駅の仮地点で16日分の天気とNHK RSSの見出し3件を取得し、壁紙へ反映できることを確認しました。ニュース取得にAPIキーは不要です。

### 天気・ニュースの日次取得

`examples/data-sources.ini.example` を `data-sources.ini` へコピーし、緯度・経度・タイムゾーンを設定します。ニュースはNHKの公開RSSを取得するため、APIキーや追加のユーザー登録は不要です。

```powershell
cargo run --release --offline -- refresh-data
cargo run --release --offline -- install-data-schedule --at 02:00 --interval-hours 1
cargo run --release --offline -- data-schedule-status
```

最初のJSON生成が成功したら、壁紙の既存タスクを生成JSONを読む設定で再登録します。

```powershell
cargo run --release --offline -- install-schedule --data data/calendar-dashboard-data-v2.json --interval-minutes 1
```

`update` はWindowsのデスクトップ壁紙を変更します。設定は [dashboard.ini](dashboard.ini) で編集できます。コマンドの詳細と設計上の範囲は [docs/commands.md](docs/commands.md) と [docs/design.md](docs/design.md) を参照してください。

## ログ

実行ログは `logs/wallpaper-dashboard.jsonl` にUTF-8 JSON Lines形式で保存されます。開始・終了・失敗は常に記録し、詳細を端末にも表示するには `-debug` を付けます。

```powershell
cargo run --release --offline -- render -debug
```

ログは1 MiBでローテーションし、現行1個と過去3世代を保持します。詳細は [docs/logging.md](docs/logging.md) を参照してください。

## 作業管理

- 次に行う作業: [tasks/README.md](tasks/README.md)
- 後回しにする改善・機能: [issues/README.md](issues/README.md)
- 次段階のJSON入力契約: [docs/data-input-v1.md](docs/data-input-v1.md)
- 画像生成パイプライン設計: [docs/rendering-pipeline.md](docs/rendering-pipeline.md)
- 実行前計画と実績レビュー: [docs/implementation-command-log.md](docs/implementation-command-log.md)
- ToolUseの計画方法: [docs/tool-use.md](docs/tool-use.md)

## ソース構成

- `src/main.rs` — 起動処理と必須の開始・終了・失敗ログ。
- `src/cli.rs` — CLI引数とコマンドの振り分け。
- `src/config.rs` — 設定ファイルの作成と読込。
- `src/data.rs` — バージョン付きJSONの構文解析と検証。
- `src/data_provider.rs` — JSONファイル/データなしproviderと共有reader呼出。
- `src/data_refresh.rs` — Open-Meteo/NHK RSSの応答をJSON v2へまとめる日次更新。
- `src/rss.rs` — NHKニュースRSSから見出しを抽出する限定XML parser。
- `src/layout_source.rs` / `src/layout_ir.rs` / `src/layout.rs` — レイアウトXMLの解析・検証、確定版の書き出し、行/列とweightによる領域計算。
- `src/renderer.rs` — 計算済みの領域へ各部品と表示データを描画し、BMPを書き出し。
- `src/scheduler.rs` — Windowsタスクスケジューラへの自動更新登録・照会・解除。
- `src/wallpaper.rs` — Windows壁紙API。
- `src/logging.rs` — JSONL出力、debug表示、ローテーション。

## 現在の範囲

カレンダー画面は [XMLレイアウト](layouts/calendar-dashboard.xml) を `compile-layout` で確定してから描画します。ローカルJSON v2を使い、Windows GDIのYu Gothic UIで日本語を描きます。JSON v1の旧項目パネルも互換入力として残しています。天気とNHKニュースRSSの日次取得を実装し、Task Schedulerへ06:00更新と1分ごとの壁紙反映を登録済みです。外部カレンダー連携、任意フォント選択、個別モニター指定、静的背景画像キャッシュは未実装です。
