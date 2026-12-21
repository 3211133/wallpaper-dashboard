# Wallpaper Dashboard

Windows用の壁紙ダッシュボードです。編集可能なXMLレイアウトと設定・JSONデータから壁紙のPNGを生成します。外部クレートはPNG出力の `png` とJSON読込の `serde_json`（と、その読み取りを実装するための `serde_core`）だけで、ほかはRust標準ライブラリで書いています。

## リリース版を使う（ビルド不要）

[Releases](https://github.com/3211133/wallpaper-dashboard/releases) から `wallpaper-dashboard-<版>-windows-x64.zip` を取り、置きっぱなしにできるフォルダーへ展開します。定期タスクは展開したフォルダーと中の実行ファイルを指すので、登録後は移動しないでください。そのフォルダーでPowerShellを開いて次を実行します。

```powershell
.\wallpaper-dashboard.exe init
```

```powershell
Copy-Item examples\data-sources.ini.example data-sources.ini
```

`data-sources.ini` に緯度・経度（必要ならGoogleカレンダーのiCal URL）を書いてから、データを取り、2つの定期タスクを登録します。天気やニュースが要らなければ `weather=off` / `news=off` を書くと、そこには接続しません。

```powershell
.\wallpaper-dashboard.exe refresh-data
```

```powershell
.\wallpaper-dashboard.exe install-data-schedule --at 02:00 --interval-hours 1
```

```powershell
.\wallpaper-dashboard.exe install-schedule --data data/calendar-dashboard-data-v2.json --interval-minutes 1
```

`weather=off` と `news=off` を両方書き、カレンダーのURLも書かなければ、上の手順のまま一切通信しません（予定は `data/calendar-dashboard-data-v2.json` に手で書けば残ります）。空になったニュース欄と「今日の空」欄は、`layouts/calendar-dashboard.xml` から `<news>` と `<sky>` を消して `compile-layout` すると消え、そのぶんカレンダーが広がります。

署名していない実行ファイルのため、初回にSmartScreenの警告が出ることがあります。代わりに、zipがこのリポジトリのGitHub Actionsでビルドされたことを次の方法で確かめられます。

- 出どころの証明（要 [GitHub CLI](https://cli.github.com/)）：成功すると、ビルドしたワークフローとコミットが表示されます。

  ```powershell
  gh attestation verify wallpaper-dashboard-<版>-windows-x64.zip --repo 3211133/wallpaper-dashboard
  ```

- 指紋の照合：表示された値が、リリースに添付した `SHA256SUMS.txt` の値と同じなら、zipは公開時から変わっていません。

  ```powershell
  (Get-FileHash wallpaper-dashboard-<版>-windows-x64.zip -Algorithm SHA256).Hash
  ```

以下の `cargo run --release --offline --` は、リリース版では `.\wallpaper-dashboard.exe` に読み替えます。

### リリースの作り方

GitHubの **Actions > release > Run workflow** で、ブランチは `main` のまま、上げる位置（`patch` / `minor` / `major`）を選んで実行します。いちばん大きい `vX.Y.Z` タグから次の版を計算し、`main` の最新コミットをWindowsでテスト・ビルドして、zipを付けたリリースを公開します。タグはリリースを公開するときに、ビルドしたコミットへ付きます。

版は [tools/release-version.ps1](tools/release-version.ps1) がビルドの直前に `Cargo.toml` へ書き込むので、`version` を手で上げる必要はありません（リポジトリの `version` は開発中の目安です）。`main` 以外から実行したとき、計算した版のタグがすでにあるとき、依存クレートに既知の脆弱性があるときは失敗します。

版を自分で決めたいときは、`main` に入ったコミットに `vX.Y.Z` のタグをプッシュしても同じようにリリースされます。

```powershell
git tag v1.2.3
```

```powershell
git push origin v1.2.3
```

配布物を守るための仕組み：

- ビルドは読み取り専用の権限で動かし、リリースを作る権限は、クレートのコードを動かさない最後の段階だけに渡します。依存クレートのビルド処理が乗っ取られても、リリースは書き換えられません。
- zipには出どころの証明（GitHubのartifact attestation）と `SHA256SUMS.txt` を付けます。
- 使うGitHub Actionsはコミットの固定ID（SHA）で指定し、Dependabotが更新します。
- 依存クレートは [deny.toml](deny.toml) の規則（既知の脆弱性、取り下げ済みの版、ライセンス、取得元はcrates.ioのみ）で、プルリクエストごと・毎週・リリース前に `cargo-deny` で検査します。zipの中身は [tools/package-release.ps1](tools/package-release.ps1) が決め、`cargo build --release` の後に手元で実行しても同じzipが `dist\` にできます。

## ソースからビルドする

最初のビルドだけはクレートの取得にネットワークが要ります（`cargo fetch`）。以後は `--offline` で動きます。

```powershell
cargo build --release --offline
cargo run --release --offline -- init
cargo run --release --offline -- compile-layout
cargo run --release --offline -- render
```

`wallpaper.png` を確認してから、壁紙として使う場合は次を実行します。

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

カレンダー画面のJSON v2は [docs/calendar-data-v2.md](docs/calendar-data-v2.md)、天気・ニュースの取得は [docs/weather-news-refresh-v1.md](docs/weather-news-refresh-v1.md)、Googleカレンダーの予定の取り込みは [docs/google-calendar-ical-v1.md](docs/google-calendar-ical-v1.md) を参照してください。`refresh-data` と日次タスク管理コマンドを実装済みです。天気は来週分まで、ニュースはNHK RSSの見出しを最大20件取得します。ニュース取得にAPIキーは不要です。

### 天気・ニュースの日次取得

`examples/data-sources.ini.example` を `data-sources.ini` へコピーし、緯度・経度・タイムゾーンを設定します。ニュースはNHKの公開RSSを取得するため、APIキーや追加のユーザー登録は不要です。Googleカレンダーの予定を出すときは、同じファイルに `calendar_ics_url=`（iCal形式の非公開URL）を足します。

```powershell
cargo run --release --offline -- refresh-data
cargo run --release --offline -- install-data-schedule --at 02:00 --interval-hours 1
cargo run --release --offline -- data-schedule-status
```

最初のJSON生成が成功したら、壁紙の既存タスクを生成JSONを読む設定で再登録します。

```powershell
cargo run --release --offline -- install-schedule --data data/calendar-dashboard-data-v2.json --interval-minutes 1
```

`update` はWindowsのデスクトップ壁紙を変更します。[dashboard.ini](dashboard.ini) は出力画像の幅と高さだけを持ちます。コマンドの詳細は [docs/commands.md](docs/commands.md) を参照してください。

## ログ

実行ログは `logs/wallpaper-dashboard.jsonl` にUTF-8 JSON Lines形式で保存されます。開始・終了・失敗は常に記録し、詳細を端末にも表示するには `-debug` を付けます。

```powershell
cargo run --release --offline -- render -debug
```

ログは1 MiBでローテーションし、現行1個と過去3世代を保持します。詳細は [docs/logging.md](docs/logging.md) を参照してください。

## 作業管理

- 次に行う作業: [tasks/README.md](tasks/README.md)
- 後回しにする改善・機能: [issues/README.md](issues/README.md)
- 画像生成パイプライン設計: [docs/rendering-pipeline.md](docs/rendering-pipeline.md)
- 過去の設計メモ・作業記録: [docs/archive/](docs/archive/)

## ソース構成

- `src/main.rs` — 起動処理と必須の開始・終了・失敗ログ。
- `src/cli/` — コマンドの振り分けと `update` の流れ（`mod.rs`）、引数とヘルプ（`args.rs`）、描画入力の読み込み（`render.rs`）、更新が要るかの判定（`update_state.rs`）。
- `src/paths.rs` — データフォルダー（設定・画像・データ・ログ）と同梱ファイルの場所の決め方。
- `src/config.rs` — `dashboard.ini`（幅・高さ、`wallpaper_mode`）の作成と読込。
- `src/calendar.rs` / `src/clock.rs` — 日付計算・祝日、現在時刻。
- `src/logging.rs` — JSONL出力、debug表示、ローテーション（複数プロセスが同時に書いても壊れないよう名前付きミューテックスで順番に書く）。
- `src/sensors.rs` — Bluetooth電池残量とPCの状態を5分ごとに測り、間は `data/sensors-cache.txt` の値を使う。
- `layouts/` — レイアウトXML（編集する元）、確定版、スキーマ `layout-v2.xsd`。`tools/validate-layout.ps1` でXSD検証できる。
- `src/layout/` — レイアウトの木構造と領域計算（`mod.rs`）、XMLの解析・検証（`source.rs`）、確定版の読み書き（`compiled.rs`）。
- `src/data/` — JSON v2の検証（`mod.rs`）、serde_jsonでの読み取りと検証用の補助（`json.rs`）、RSS解析（`rss.rs`）、iCal解析（`ical.rs`）。
- `src/data/refresh/` — 天気・ニュース・カレンダーの取得：設定（`settings.rs`）、HTTPS取得（`fetch.rs`）、天気の解析（`weather.rs`）、見出しの統合（`news.rs`）、JSONの書き出し（`output.rs`）。
- `src/render/` — 描画の入口（`mod.rs`）と部品ごとの描画：`clock.rs`、`week.rs`、`news.rs`、`battery.rs`、`weather_icon.rs`。`sky.rs`（今日の空）、`system.rs`（PCの状態）。画素バッファは `canvas.rs`、PNG/BMP出力は `output.rs`。
- `src/platform/` — Windows API：壁紙（モニターごとの設定は `IDesktopWallpaper`）、タスクスケジューラ、Bluetooth電池残量、CPU・メモリ・ディスク、GDI文字描画。
- `src/bin/hidden-launcher.rs` — 定期タスクが起動する小さな実行ファイル。本体を画面なしで起動し、終了コードを返す（VBScriptの代わり）。
- `fonts/` — 日本語の文字に使うDotGothic16（OFL）。アプリ内だけで読み込む。数字は時計と同じ5×7ドットを自前で描く。

## 現在の範囲

カレンダー画面は [XMLレイアウト](layouts/calendar-dashboard.xml) を `compile-layout` で確定してから描画します。ローカルJSON v2を使い、同梱のDotGothic16（無ければYu Gothic UI）で日本語を描きます。天気とNHKニュースRSS、GoogleカレンダーのiCalの取得を実装し、Task Schedulerへ1時間ごとのデータ更新と1分ごとの壁紙反映を登録済みです。壁紙はモニターごとにその解像度で描いて設定します（`wallpaper_mode=single` で1枚に戻せます）。任意フォント選択、静的背景画像キャッシュは未実装です。

## ライセンス

MIT License（[LICENSE](LICENSE)）。同梱フォント `fonts/DotGothic16-Regular.ttf` は SIL Open Font License 1.1（[fonts/OFL.txt](fonts/OFL.txt)）。
