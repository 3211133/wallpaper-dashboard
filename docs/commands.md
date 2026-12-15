# コマンド仕様 — 実装中

更新日：2026-12-15

レイアウトの仕様は [layout-source-v2.md](layout-source-v2.md)。レイアウトXMLを編集したら、`render` / `update` より前に `compile-layout` を実行する。

## CLI

実行ファイル名：`wallpaper-dashboard`

### `init`

`wallpaper-dashboard init [--config <path>] [-debug | --debug]`

設定雛形を新規作成する。既定パスは `dashboard.ini`。ファイルがすでにある場合は上書きせず失敗する。

### `render`

`wallpaper-dashboard render [--config <path>] [--output <path>] [--data <path>] [-debug | --debug]`

設定と確定済みレイアウト `layouts/calendar-dashboard.compiled.xml` を読み、壁紙画像を生成する。既定の入出力は `dashboard.ini` と `wallpaper.bmp`。`--data` は任意で、JSON v1は従来の項目パネル、JSON v2はXMLレイアウトのカレンダー画面を描画する。`--layout <xml>` を付けると、確定前のレイアウトXMLを直接読んでプレビューできる（`render` のみ）。デスクトップ設定は変更しない。

### `update`

`wallpaper-dashboard update [--config <path>] [--output <path>] [--data <path>] [-debug | --debug]`

コンパイル済みレイアウト、設定、任意のJSONを読み、画像を生成してWindowsのデスクトップ壁紙に適用する。JSON v2はレイアウトへ合成し、v1は互換パネルへ描く。デスクトップの見た目を変更する副作用があるため、明示的に呼び出す。

### `compile-layout`

`wallpaper-dashboard compile-layout`

既定の `layouts/calendar-dashboard.xml` を検証し、正規化した確定版 `layouts/calendar-dashboard.compiled.xml` を書き出す。1920×1080で領域が収まるかも確認する。XMLを編集した後に一度だけ実行する。書き込みに失敗しても既存の確定版を保つ。引数は受け付けない。

### `install-schedule`

`wallpaper-dashboard install-schedule [--interval-minutes <1..1440>] [--config <path>] [--output <path>] [--data <path>] [-debug | --debug]`

現在のWindowsユーザー向けに、自動壁紙更新タスクを登録する。既定は1分ごとの定期実行で、初回は登録から指定周期後。指定した間隔、設定、出力、任意のJSON入力を保存し、各回は既定の確定済みレイアウトを作業ディレクトリから読む。登録後はGUIや毎回の手動コマンドなしで実行する。別個のログオントリガーは作らない。タスクは対話トークンで動き、スリープ中に逃した実行を復帰後に補う。PC自体は起こさない。定期実行はWindows Script Hostから非表示・同期実行し、アプリのJSONLログと終了コードを維持する。手動CLIの標準出力・標準エラーには影響しない。

### `schedule-status` と `remove-schedule`

`wallpaper-dashboard schedule-status` で登録状態を照会し、`wallpaper-dashboard remove-schedule` で登録を解除する。

### `refresh-data`

`wallpaper-dashboard refresh-data [--config <data-sources.ini>] [--output <path>] [-debug | --debug]`

Open-Meteoの天気予報とNHKニュースRSSを取得し、既定では `data/calendar-dashboard-data-v2.json` を更新する。`--config` は `data-sources.ini` を指し、`latitude`, `longitude`, `timezone` を設定する。ニュース取得にAPIキーは不要。片方の取得やJSON検証に失敗した場合は、前回の出力を置き換えない。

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
- JSON v1互換サンプルから画像生成：`cargo run --release --offline -- render --data examples/dashboard-data-v1.json`
- カレンダーサンプルから1920x1080プレビュー生成：`cargo run --release --offline -- render --data examples/calendar-dashboard-data-v2.json --output target/calendar-preview.bmp`
- 1024x768プレビュー生成：`cargo run --release --offline -- render --config examples/dashboard-4x3.ini --data examples/calendar-dashboard-data-v2.json --output target/calendar-preview-4x3.bmp`
- レイアウト層の単体テスト：`cargo test --offline`
- ログローテーションの境界検証：`.\tools\verify-log-rollover.ps1`（検証用ファイルを `target/` 配下に作成）
- JSON入力エラー処理の検証：`.\tools\verify-data-input.ps1`（検証用ファイルを `target/` 配下に作成）
### 診断用スクリプト（一回限り）

- 対話ユーザーセッションでの壁紙適用確認：`.\tools\apply-wallpaper-interactive.ps1`（一時タスクを登録・実行後に削除し、アプリの必須ログで結果判定）
- Windowsの壁紙COM APIで適用・読み戻し確認：`.\tools\apply-wallpaper-com.ps1`（`IDesktopWallpaper`を使う。Windowsログオン中ユーザーの通常の対話型PowerShellから実行する）

通常起動が実行ポリシーで拒否される場合は、ポリシーを恒久変更せず、次のコマンドで新しいPowerShellプロセスだけに `Bypass` を指定する。

`powershell.exe -NoProfile -ExecutionPolicy Bypass -File "C:/Users/sempa/Documents/desktop-background/tools/apply-wallpaper-com.ps1"`

`render` の既定出力画像は画像ビューアで確認できる。`update` は一回分のWindows壁紙更新を行い、Windowsが返す現在パスと生成BMPを照合する。

初期調査では管理された実行シェルやPowerShellヘルパーから壁紙API・Task Schedulerへのアクセスが拒否されたが、その後リリースアプリの `update` で壁紙適用とWindowsのパス読み戻し一致を確認した。定期タスクも登録済みで、`schedule-status` と `logs/wallpaper-dashboard.jsonl` の `wallpaper.update.skipped`、`wallpaper.apply.completed` / `wallpaper.apply.failed`、`command.completed` / `command.failed` から実行結果を確認できる。以前のPowerShellヘルパー実行依頼は不要。

## 実行前計画と事後レビュー

この一覧はCLI仕様であり、実際の作業で叩くシェルコマンドを網羅する計画表ではない。コマンドを実行する前に、`docs/implementation-command-log.md` の計画欄へ次を記入する。

| 項目 | 記載内容 |
|---|---|
| コマンドID・正確な文字列 | PowerShell等へ貼り付ける完全なコマンド |
| 目的・対象 | 読む／書くファイルや実行するプログラム |
| 予想 | 終了コード、主要な出力、期待する状態変化 |
| 副作用 | 生成・上書き・設定変更の有無 |

実行後に実績を記入し、予想との一致／差異と対応を確認する。未登録のコマンドが必要になったら、実行前に計画欄へ追加する。先に実行してしまった場合は `UNPLANNED` と明示し、理由・結果・再発防止を事後レビューへ記録する。Computer Useなどのツール操作は [tool-use.md](tool-use.md) の計画欄で同じ手順を取る。
