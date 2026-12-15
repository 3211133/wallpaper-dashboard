# 実装コマンド・ToolUseの計画差分

事前計画に記載せず実行した開発コマンド/ToolUseと理由を記録する。計画済みの実行結果は[implementation-command-log.md](implementation-command-log.md)、計画したUI/外部ToolUseは[tool-use.md](tool-use.md)を参照。

## D-001 — 作業再開時の状況読み取り

- 実行: `Get-Content docs/implementation-command-log.md -Tail 24; Get-Content docs/tool-use.md -Tail 18; Get-ChildItem -Force -Name`
- 理由: 会話要約から作業を再開し、直近のC-348/WU-106実行記録とworkspace構成を復元する必要があった。
- 影響: 読み取りのみ。ファイル変更なし。

## D-002 — Bluetooth PnP property keyの追加探索

- 実行: Microsoft Learnと公開実装を使い、`DEVPKEY_Bluetooth_BatteryLevel`のGUID/PID、およびPnP接続状態の候補を追加検索した（WU-108）。
- 理由: WU-107ではGATT/WinRTを中心に調べたが、PnP providerのほうがアプリ内で短く直接取得できる可能性があり、実装方式の比較が必要になった。
- 影響: 外部資料の読み取りのみ。keyはWindows SDKに名前付き定義がないことを設計資料へ明記し、将来の互換性課題としてISSUE-011に残した。

## D-003 — 作業再開時のGit状態確認

- 実行: `git status --short`
- 理由: 再開時に未コミット差分を把握するため。
- 結果: workspace直下に`.git`がなく、`fatal: not a git repository`で状態確認できなかった。
- 影響: 読み取りのみ。ファイル変更なし。

## D-004 — Task Scheduler実行・結果照会の権限再試行

- 計画コマンド: `schtasks.exe /Run /TN "Wallpaper Dashboard Auto Update"`、`schtasks.exe /Query /TN "Wallpaper Dashboard Auto Update" /V /FO LIST`（C-380）。
- 実行: sandbox通常権限では両方とも`ERROR: The network address is invalid`。同じコマンドを権限付きで再実行し、起動成功とLast Result `0`を確認。
- 理由: sandboxからWindows Task Schedulerへの接続が許可されず、壁紙への実反映確認に必要だった。
- 影響: 既存の非表示定期タスクを一度実行し、ユーザー壁紙が更新された。これはユーザーが許可済みの反映確認。

## D-005 — 週高さ訂正パッチの文脈不一致

- 実行: C-385のファイル更新で`apply_patch`を実行したが、TASK-016の期待文字列が現行文書と一致せず失敗した。
- 理由: task結果の既存表記とパッチのcontextがずれていた。
- 影響: パッチ全体は適用されず、ファイル変更なし。現況を読んで小さなcontextに分けて再適用する。

## D-006 — 訂正後の実績追記context不一致

- 実行: C-385/WU-122の実績を記録する`apply_patch`がcontext不一致で失敗。
- 理由: C-385欄の実際の追記位置とパッチが想定した文面が一致しなかった。
- 影響: パッチ全体は適用されず、ファイル変更なし。該当ログ末尾を読み、記録を追記する。

## D-007 — XML/IR設計資料パッチのcontext不一致

- 実行: C-391の複数資料・XML更新パッチが、IR version説明文の完全一致に失敗。
- 理由: パッチに記載した文が資料内の段落全体と一致しなかった。
- 影響: パッチ全体は適用されず、コード以外の対象ファイル変更なし。小分けにして再適用する。

## D-008 — 利用者向けメモ更新context不一致

- 実行: C-391の利用者向けメモ更新`apply_patch`がcontext不一致で失敗。
- 理由: 実行中のメモ本文がパッチで想定した文と異なっていた。
- 影響: パッチ全体は適用されず、ファイル変更なし。現行内容を読み、反映結果を正確に直す。

## D-009 — 下段拡張パッチのformatter context不一致

- 実行: C-393の複数ファイル`apply_patch`がlayout source testのcontext不一致で失敗。
- 理由: 直前の`cargo fmt`でtest文が複数行へ整形されていた。
- 影響: パッチ全体は適用されず、対象ファイル変更なし。実際のtest/renderer文面を読んで小分けに適用する。

## D-010 — ニュース欄ToolUse追記context不一致

- 実行: C-395のcommand/tool-use計画追記パッチがcontext不一致で失敗。
- 理由: WU-129の実績行を前提にしたが、WU-129はまだ計画状態だった。
- 影響: パッチ全体は適用されず、対象ファイル変更なし。存在する計画行の後ろへ追加する。

以後の例外は、実行後にここへ追加して理由・影響を残す。
