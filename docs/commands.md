# コマンド仕様 — 実装中

更新日：2026-12-15

レイアウトの仕様は [layout-source-v2.md](layout-source-v2.md)。レイアウトXMLを編集したら、`render` / `update` より前に `compile-layout` を実行する。

## CLI

実行ファイル名：`wallpaper-dashboard`

### ファイルの置き場所

設定・生成画像・データ・ログは「データフォルダー」に置く。データフォルダーは次の順で最初に当てはまるもの。

1. 環境変数 `WALLPAPER_DASHBOARD_HOME`（相対パスなら、いまのフォルダーから絶対パスにする）
2. いまのフォルダー（`dashboard.ini` があるとき）
3. プログラムのフォルダー（`dashboard.ini` があるとき）
4. `%LOCALAPPDATA%\WallpaperDashboard`

同梱のフォント（`fonts/`）とレイアウト（`layouts/`）は、データフォルダーになければプログラムの隣から読む。以下の「既定パス」はデータフォルダーからの相対パス。`--config` などで渡したパスは、いまのフォルダーから見た相対パスとして扱う。失敗したときは、選んだデータフォルダーと理由を表示する。移行手順は [ISSUE-007](../issues/issue-007-runtime-paths.md) を参照。

### `show-paths`

`wallpaper-dashboard show-paths`

データフォルダーとその選ばれた理由、各ファイルの実際の場所を表示する。

### `list-monitors`

`wallpaper-dashboard list-monitors`

壁紙を設定できるモニターの番号、実解像度、ID、いまの壁紙を表示する。番号は `update` が付ける画像の番号と同じ。

### `init`

`wallpaper-dashboard init [--config <path>] [-debug | --debug]`

設定雛形を新規作成する。既定パスは `dashboard.ini`。雛形には幅・高さ、`wallpaper_mode=per-monitor`、`holidays=japan` が入る。`holidays=none` で日本の祝日を出さず、`holiday=2026-12-29 年末休み`（複数行可、名前は省略可）で自分の休日を祝日と同じ赤で出す。ファイルがすでにある場合は上書きせず失敗する。

### `render`

`wallpaper-dashboard render [--config <path>] [--output <path>] [--data <path>] [-debug | --debug]`

設定と確定済みレイアウト `layouts/calendar-dashboard.compiled.xml` を読み、壁紙画像を生成する。既定の入出力は `dashboard.ini` と `wallpaper.png`。出力の拡張子が `.png` ならPNG（可逆圧縮、約0.3MB）、`.bmp` なら24ビットBMP（約6MB）で書く。`--data` は任意で、JSON v2（[calendar-data-v2.md](calendar-data-v2.md)）を読む。`--layout <xml>` を付けると、確定前のレイアウトXMLを直接読んでプレビューできる（`render` のみ）。デスクトップ設定は変更しない。

### `update`

`wallpaper-dashboard update [--config <path>] [--output <path>] [--data <path>] [-debug | --debug]`

コンパイル済みレイアウト、設定、任意のJSONを読み、画像を生成してWindowsのデスクトップ壁紙に適用する。デスクトップの見た目を変更する副作用があるため、明示的に呼び出す。

既定（`dashboard.ini` に `wallpaper_mode` がない、または `per-monitor`）では、モニターごとにその実解像度で描画し、`--output` の名前に番号を付けたファイル（`wallpaper-1.png`、`wallpaper-2.png`…）に書いて、そのモニターだけに設定する。設定後にWindowsから読み戻して一致を確かめる。あるモニターで失敗しても、そのモニターは以前の壁紙のまま残り、ほかのモニターは更新する（コマンドは失敗として終わる）。モニターの増減や解像度の変更は次の実行で反映する。`wallpaper_mode=single` では、従来どおり `dashboard.ini` の幅・高さで1枚を描き、全モニターに設定する。モニターごとの設定ができないときも、この方法に切り替えて続ける。

表示する内容が前回と同じで、その画像がまだ壁紙になっていれば、描画と設定を省く（`wallpaper.update.skipped`）。

### `compile-layout`

`wallpaper-dashboard compile-layout`

既定の `layouts/calendar-dashboard.xml` を検証し、正規化した確定版をデータフォルダーの `layouts/calendar-dashboard.compiled.xml` に書き出す。1920×1080で領域が収まるかも確認する。XMLを編集した後に一度だけ実行する。書き込みに失敗しても既存の確定版を保つ。引数は受け付けない。

### `install-schedule`

`wallpaper-dashboard install-schedule [--interval-minutes <1..1440>] [--config <path>] [--output <path>] [--data <path>] [-debug | --debug]`

現在のWindowsユーザー向けに、自動壁紙更新タスクを登録する。既定は1分ごとの定期実行で、初回は登録から指定周期後。指定した間隔、設定、出力、任意のJSON入力を保存し、各回は既定の確定済みレイアウトを作業ディレクトリから読む。登録後はGUIや毎回の手動コマンドなしで実行する。別個のログオントリガーは作らない。タスクは対話トークンで動き、スリープ中に逃した実行を復帰後に補う。PC自体は起こさない。定期実行は同じビルドでできる `hidden-launcher.exe` から画面なし・同期実行し、アプリのJSONLログと終了コードを維持する。手動CLIの標準出力・標準エラーには影響しない。

### `schedule-status` と `remove-schedule`

`wallpaper-dashboard schedule-status` で登録状態を照会し、`wallpaper-dashboard remove-schedule` で登録を解除する。

### `refresh-data`

`wallpaper-dashboard refresh-data [--config <data-sources.ini>] [--output <path>] [-debug | --debug]`

Open-Meteoの天気予報とNHKニュースRSSを取得し、既定では `data/calendar-dashboard-data-v2.json` を更新する。`--config` は `data-sources.ini` を指し、`latitude`, `longitude`, `timezone` を設定する。`temperature_unit=fahrenheit` で気温を華氏にでき（既定 `celsius`）、`stale_after_hours`（1〜720、既定36）で「データが古い」と出すまでの時間を変えられる。天気は取得した全日（最大16日）を書き、どの週に出すかはレイアウトの `<week weather>` で決める。`weather=off` / `news=off` でそれぞれ取得をやめられ、オフの取得元には接続しない（`weather=off` なら緯度・経度は不要）。両方オフでカレンダーも無ければ通信しない。ニュース取得にAPIキーは不要。`news_feed`（複数可、先頭が必須のフィード）でニュースの取得元を変えられ、省略時はNHKの5フィード。`calendar_ics_url`（複数可）があれば、iCalの予定で画面の21日分の `events` を置き換える。取得元はそれぞれ独立していて、どれかが失敗してもその分だけ前回の内容を残し、他は更新する（[google-calendar-ical-v1.md](google-calendar-ical-v1.md)）。このとき終了コードは失敗になり、`generated_at` も前回のままなので古さの表示が隠れない。JSON検証に失敗した場合は、前回の出力を置き換えない。

### `install-data-schedule`、`data-schedule-status`、`remove-data-schedule`

`install-data-schedule [--at <HH:MM>] [--interval-hours <1..24>]` は別の隠しTask Schedulerタスクを登録する。既定は毎日06:00ローカル時刻に1回。`--interval-hours` を24未満にすると、`--at` の時刻から指定時間おきに1日中繰り返す（例：`--at 02:00 --interval-hours 1` で毎時）。最初の実行は次に来る `--at` の時刻。`data-schedule-status` で状態を照会し、`remove-data-schedule` で解除する。データ出力ができたら壁紙側の既存タスクを `install-schedule --data data/calendar-dashboard-data-v2.json` で登録し直す。

### `--help`, `-h`, `--version`, `-V`

ヘルプまたはバージョンを表示して正常終了する。

未定義の引数、未知のオプション、引数不足、無効な設定はエラー終了する。

### `-debug`, `--debug`

`init`, `render`, `update`, `install-schedule` に指定すると、詳細イベントをログファイルと標準エラーに出力する。通常時も必須イベントはログファイルへ記録する。ログ形式、必須イベント、ローテーションは [logging.md](logging.md) を参照。

## 開発・利用時のコマンド

実装に入る前に定義したコマンドは以下。作業ディレクトリはプロジェクトルート。

- ビルド：`cargo build --release --offline`
- Rustコード整形：`cargo fmt --all`
- 初期設定作成：`cargo run --release --offline -- init`
- XMLレイアウトを検証して確定：`cargo run --release --offline -- compile-layout`
- 画像生成：`cargo run --release --offline -- render`
- 壁紙適用：`cargo run --release --offline -- update`
- ヘルプ：`cargo run --release --offline -- --help`
- バージョン：`cargo run --release --offline -- --version`
- 自動更新の登録：`cargo run --release --offline -- install-schedule [--interval-minutes 1]`
- 自動更新の状態確認：`cargo run --release --offline -- schedule-status`
- 自動更新の解除：`cargo run --release --offline -- remove-schedule`
- 詳細ログ付き画像生成：`cargo run --release --offline -- render -debug`
- カレンダーサンプルから1920x1080プレビュー生成：`cargo run --release --offline -- render --data examples/calendar-dashboard-data-v2.json --output target/calendar-preview.bmp`
- 1024x768プレビュー生成：`cargo run --release --offline -- render --config examples/dashboard-4x3.ini --data examples/calendar-dashboard-data-v2.json --output target/calendar-preview-4x3.bmp`
- レイアウト層の単体テスト：`cargo test --offline`

`render` の既定出力画像は画像ビューアで確認できる。`update` は一回分のWindows壁紙更新を行い、Windowsが返す現在パスと生成画像を照合する。

初期調査では管理された実行シェルやPowerShellヘルパーから壁紙API・Task Schedulerへのアクセスが拒否されたが、その後リリースアプリの `update` で壁紙適用とWindowsのパス読み戻し一致を確認した。定期タスクも登録済みで、`schedule-status` と `logs/wallpaper-dashboard.jsonl` の `wallpaper.update.skipped`、`wallpaper.apply.completed` / `wallpaper.apply.failed`、`command.completed` / `command.failed` から実行結果を確認できる。以前のPowerShellヘルパー実行依頼は不要。
