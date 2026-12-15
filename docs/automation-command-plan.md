# Automation work command plan

この作業では、実行前に確認対象・期待結果を記録し、実行後に実際の結果を `implementation-command-log.md` に反映する。

| ID | 実行前に定めたコマンド | 期待する結果 |
|---|---|---|
| C-088 | `Select-String -Path .\docs\commands.md -Pattern 'apply-wallpaper|管理された|update|Task Scheduler|PowerShell' -Context 0,2` | 関連する利用・診断コマンドの記述と前後2行を表示し、自動化が未実装であることを確認できる。 |
| C-089 | `Get-Content .\for-user\2026-12-13-progress.md -Tail 12` | ユーザー向け進捗メモの末尾12行を表示し、追記内容と重複しないよう確認できる。 |
| C-090 | `Select-String -Path .\docs\implementation-command-log.md -Pattern 'C-067|C-068|C-069|C-070|C-071' -Context 0,1` | 対象コマンド行を表示し、実行済み結果の記録先を特定できる。 |
| C-091 | `Get-Content .\docs\design.md -Tail 45` | 設計書の末尾45行を表示し、既存の設計・自動化記述を確認できる。 |
| C-092 | `rg --files -g '!target'` | ビルド成果物を除いたプロジェクトのファイル一覧を表示し、自動化実装の対象を把握できる。 |
| C-093 | `rg -o '^\| C-\d{3} \|' docs/implementation-command-log.md | Sort-Object -Unique | Select-Object -Last 12` | コマンドログの行IDを一意に列挙し、実際に記録済みの最大IDを特定できる。 |
| C-094 | `Select-String -Path .\docs\tool-use.md -Pattern 'WU-015|^## ' -Context 0,1` | WU-015の実績と節構成を確認し、実行済みToolUseの記録位置を特定できる。 |

> 採番上の反省: 上記7件は実行前に本書に定義したが、中央ログに移す際の採番確認を省き、C-070〜C-074を仮置きした。そのうちC-070〜C-072は既存利用済みだったため、実績を未使用のC-088〜C-094へ付け替える。

| C-095 | `Get-Content .\tasks\task-005-scheduled-auto-update.md` | 進行中Taskの自動化要求・未決事項・実施手順を確認できる。 |
| C-096 | `Get-Content .\src\cli.rs` | 現在のCLI構造と追加可能なセットアップ・スケジュール操作を確認できる。 |
| C-097 | `Get-Content .\src\main.rs` | コマンド分岐と実行時パス・終了処理を確認できる。 |
| C-098 | `Get-Content .\src\wallpaper.rs` | 壁紙適用API・エラー条件と読み戻し実装の有無を確認できる。 |
| C-099 | `Get-Content .\Cargo.toml` | 依存・ビルド対象・Windows固有設定を確認できる。 |
| C-100 | `Get-Content .\src\logging.rs` | タスクの作業ディレクトリと必須ログ出力の関係を確認できる。 |
| C-101 | `Get-Content .\docs\implementation-command-log.md -Tail 14` | 中央ログ末尾の正確な内容を確認し、実績行を重複なく追記できる。 |
| C-102 | `Get-Content .\README.md` | 利用者向け導入・自動実行の記載を既存構成に合わせられる。 |
| C-103 | `Get-Content -Encoding UTF8 .\docs\tool-use.md -TotalCount 44` | WU-015の重複行を正確に読み、実績記録とWU-016計画の追加位置を特定できる。 |
| C-104 | `Get-Content -Encoding UTF8 .\issues\issue-002-scheduler.md` | 更新契機・スリープ復帰・多重起動要件の現行記述を確認できる。 |
| C-105 | `Get-Content -Raw -Encoding UTF8 .\src\cli.rs` | CLI変更の配置・引数処理・ヘルプ表示に構文や制御フローの誤りがないか確認できる。 |
| C-106 | `Get-Content -Raw -Encoding UTF8 .\src\scheduler.rs` | Task Scheduler XMLとWindows呼び出しの実装を確認できる。 |
| C-107 | `cargo fmt --all -- --check` | Rust変更が標準フォーマットに合うか確認できる。 |
| C-108 | `cargo check --offline` | 依存取得なしで現行Windowsターゲットのコードが型検査を通るか確認できる。 |
| C-109 | `cargo build --release --offline` | 配布・スケジュール登録に使うリリースバイナリが生成できる。 |
| C-110 | `cargo run --release --offline -- --help` | 新しい登録・照会・解除CLIが利用ヘルプに出る。 |
| C-111 | `cargo run --release --offline -- update` | ユーザーが依頼した反映確認として、BMP生成後にWindows APIへ設定し、返却パスがBMPと一致するか確認する。失敗時はスケジュールを登録しない。 |
| C-112 | `cargo run --release --offline -- install-schedule --interval-minutes 1` | 反映確認が成功した場合に限り、毎分の定期実行・対話トークン・非重複のユーザータスクを登録できる。別個のログオントリガーは作らない。 |
| C-113 | `cargo run --release --offline -- schedule-status` | 登録タスクの最終実行時刻・最終結果・次回実行を照会できる。 |
| C-114 | `Get-Content -Encoding UTF8 .\logs\wallpaper-dashboard.jsonl -Tail 20` | 手動またはスケジュール実行の必須ログからapply完了・command完了を判定できる。 |
| C-115 | `cargo run --release --offline -- remove-schedule` | 登録後に権限エラー等で自動更新できない場合、作成した繰返しタスクを解除できる。 |
| C-116 | `Get-Content -Encoding UTF8 .\docs\commands.md -TotalCount 90` | 利用コマンド節の正確な本文と空行を確認し、差分適用の対象を誤らない。 |
| C-117 | `Get-Content -Encoding UTF8 .\docs\logging.md -TotalCount 70` | 必須イベント一覧と今回追加したapply完了・skipイベントの仕様を揃える。 |
| C-118 | `Get-Content -Encoding UTF8 .\tasks\task-005-scheduled-auto-update.md` | 実装済みの変更点と未完了のE2E確認が作業計画に正しく反映されているか確認する。 |
| C-119 | `Select-String -Encoding UTF8 -Path .\docs\design.md -Pattern '後続候補|入力内容|再適用スキップ|install-schedule' -Context 0,1` | 自動更新設計に残る未実装候補や重複記述を特定する。 |
| C-120 | `Get-Content -Encoding UTF8 .\src\cli.rs \| Select-Object -Skip 135 -First 125` | コンパイラが指摘した署名判定コードの文字列エスケープを正確に読み、該当範囲だけ修正する。 |
| C-121 | `cargo fmt --all -- --check` | 引用符修正後のコードをフォーマット確認し、まだ整形差分があれば識別する。 |
| C-122 | `cargo check --offline` | 引用符修正後のコードが現行Windowsターゲットで型検査を通るか確認する。 |
| C-123 | `Get-Content -Encoding UTF8 .\src\cli.rs \| Select-Object -Skip 210 -First 35` | 文字列リテラルの残りのエスケープ不具合を特定する。 |
| C-124 | `Get-Content -Encoding UTF8 .\src\main.rs -TotalCount 10` | モジュール宣言を確認し、CLIからschedulerを参照できるようにする。 |
| C-125 | `cargo fmt --all` | `cargo fmt --check`の示した整形差分をRust標準形式へ反映する。 |
| C-126 | `cargo check --offline` | scheduler参照と全コードがコンパイルできるか再確認する。 |
| C-127 | `cargo fmt --all -- --check` | 周期トリガーへ絞った更新後のRust形式を検査する。 |
| C-128 | `cargo check --offline` | 周期トリガーXMLと壁紙読み戻し・署名スキップがコンパイルできるか確認する。 |
| C-129 | `cargo build --release --offline` | 登録に使う実行ファイルを最新コードで作り直す。 |
| C-130 | `cargo run --release --offline -- update` | 直前に成功した反映と入力署名を読み、未変更なら再描画・再適用をスキップすることを確認する。 |
| C-131 | `cargo run --release --offline -- install-schedule --interval-minutes 1` | 利用者が選んだ周期実行を1分で登録し、ログオン専用トリガーを含まないタスクを作成する。 |
| C-132 | `cargo run --release --offline -- schedule-status` | 登録直後の次回時刻・最終結果とタスク名を確認する。 |
| C-133 | `Get-Content -Encoding UTF8 .\logs\wallpaper-dashboard.jsonl -Tail 20` | 手動反映成功、未変更スキップ、スケジュール起動のログを区別できる。 |
| C-134 | `cargo run --release --offline -- schedule-status` | 1分待った後に、Task Schedulerの最終実行時刻と終了コード0を確認する。 |
| C-135 | `cargo build --release --offline` | XML宣言を修正した最新ソースから登録用実行ファイルを作り直す。 |
| C-136 | `cargo run --release --offline -- install-schedule --interval-minutes 1` | XML再読込エラーが解消し、指定周期のタスク登録が成功する。 |
| C-137 | `schtasks.exe /Run /TN "Wallpaper Dashboard Auto Update"` | 登録したユーザータスクをGUIなしで一度起動し、タスクからアプリを実行できるか切り分ける。 |
| C-138 | `cargo run --release --offline -- schedule-status` | 手動起動要求後の最終実行時刻と終了コードを照会する。 |
| C-139 | `Get-Content -Encoding UTF8 .\logs\wallpaper-dashboard.jsonl -Tail 12` | タスク起動PIDのcommand.start、skip/apply、command.completedを確認する。 |
| C-140 | `schtasks.exe /Query /TN "Wallpaper Dashboard Auto Update" /XML` | Task Schedulerに保存された周期トリガー・対話型プリンシパル・設定を読み戻す。 |
| C-141 | `Get-WinEvent -FilterHashtable @{ LogName='Microsoft-Windows-TaskScheduler/Operational'; StartTime=(Get-Date).AddMinutes(-15) } \| Where-Object { $_.Message -like '*Wallpaper Dashboard Auto Update*' } \| Select-Object -First 20 TimeCreated,Id,LevelDisplayName,Message` | 自動トリガーが発火しない理由やTask Scheduler側の失敗イベントが記録されていないか読む。 |
| C-142 | `cargo fmt --all -- --check` | 初回時刻を未来に移す日付計算の形式を検査する。 |
| C-143 | `cargo check --offline` | 初回時刻計算を含むスケジューラー実装がコンパイルできる。 |
| C-144 | `cargo build --release --offline` | 初回時刻計算を含む最新リリース版を登録用に作る。 |
| C-145 | `cargo run --release --offline -- install-schedule --interval-minutes 1` | 現在の壊れた開始境界を未来の1分後へ置き換え、既存ユーザータスクを更新する。 |
| C-146 | `cargo run --release --offline -- schedule-status` | 更新した開始境界・次回実行時刻・前回結果を確認する。 |
| C-148 | `cargo run --release --offline -- schedule-status` | 初回境界を過ぎた後、Task Schedulerの最終実行時刻と終了コード0を確認する。 |
| C-149 | `Get-Content -Encoding UTF8 .\logs\wallpaper-dashboard.jsonl -Tail 12` | 自動起動で`wallpaper.update.skipped`と`command.completed`が追記されたか確認する。 |
| C-150 | `Get-Content -Encoding UTF8 .\tasks\task-001-wallpaper-access-denied.md` | 壁紙適用権限の作業記録を実測成功に更新する箇所を確認する。 |
| C-151 | `Get-Content -Encoding UTF8 .\tasks\README.md` | タスク一覧の状態・次作業リンクを更新する必要があるか確認する。 |
| C-152 | `Get-Content -Encoding UTF8 .\for-user\2026-12-13-progress.md -Tail 18` | 古い手動試行依頼の末尾を確認し、自動反映成功の進捗に置き換える。 |
| C-153 | `Get-Content -Encoding UTF8 .\docs\implementation-command-log.md -Tail 50` | コマンドログの最新表行を読み、C-103以降の実績を正しい位置へ追加する。 |
| C-154 | `Get-Content -Encoding UTF8 .\issues\README.md` | 既存Issue一覧と採番・優先度・状態の書式を確認する。 |
| C-155 | `Get-Content -Encoding UTF8 .\issues\issue-009-json-parser-library.md` | 直近Issueの本文構成を確認し、新しい運用課題を同じ形式で起票する。 |
| C-156 | `Select-String -Encoding UTF8 -Path .\docs\tool-use.md -Pattern 'WU-016|WU-017|WU-018|WU-019' -Context 0,1` | ToolUseの実行計画行を確認し、結果を一意な行へ反映する。 |
| C-157 | `Get-Content -Encoding UTF8 .\issues\issue-010-scheduled-console-window.md; Select-String -Encoding UTF8 -Path .\issues\README.md -Pattern 'ISSUE-002|ISSUE-010'` | 起票内容とIssue一覧の行・リンクが揃っているかを確認する。 |
| C-158 | `Get-Content -Encoding UTF8 .\docs\implementation-command-log.md -Tail 12` | C-103以降の実績を追記する中央ログの末尾と表構造を確認する。 |
