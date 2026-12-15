# ISSUE-010: 定期実行時の黒いコンソールウィンドウ

- 状態: Closed (2026-12-15)
- 優先度: P2
- 発生元: 定期実行中に黒い画面が一瞬表示されるという利用者報告
- 関連作業: [TASK-008](../tasks/task-008-hide-scheduled-console.md)、[TASK-005](../tasks/task-005-scheduled-auto-update.md)

## 背景と対応

Task Schedulerから定期起動したとき、黒いコンソール画面が一瞬表示され、操作中アプリからフォーカスを奪うことがあった。定期ActionをWindows標準の `wscript.exe` から `tools/run-hidden-update.vbs` へ向け、ラッパーから既存CLIをウィンドウスタイル0・同期実行で起動するようにした。手動CLIはこれまでどおり直接実行する。

## 目的

定期実行ではウィンドウ表示やフォーカス移動を起こさず、操作中のアプリがフォーカスを保って作業を続けられるようにする。手動CLIの標準出力・標準エラーと通常のJSONLログはそのまま利用できるようにする。

## 完了条件

- ログオン中のWindowsデスクトップで複数回の定期実行を観察しても、黒いウィンドウが表示されず、入力フォーカスも奪わない。
- 実行前に操作していたアプリがフォーカスを保ち、入力や作業が中断されない。
- タスクスケジューラの最終結果とアプリログで各実行の成功・失敗を引き続き確認できる。
- 壁紙パスの読み戻しによる適用確認と、手動CLIの標準出力・標準エラーに影響しない。
- 採用した起動方式と確認方法を設計・利用資料へ記録する。

## 確認結果

- 00:07:42〜00:22:43 JSTの自然周期実行で、画像生成・壁紙パス読み戻し・`command.completed exit_code=0` を複数回確認した。Task SchedulerはEnabled、直近Last Result `0`。
- 75秒間のプロセス観察でwscript/アプリのMainWindowHandleと可視コンソールホストを検出しなかった。
- User32のフォアグラウンドHWNDは、00:09:43の自然実行を含む00:09:05〜00:09:54 JSTの観察区間で変化しなかった。
- 方式、コマンド、実測値は [TASK-008](../tasks/task-008-hide-scheduled-console.md) と [implementation-command-log.md](../docs/archive/implementation-command-log.md) に記録した。GUI操作や入力の自動化は行っていない。

## 注意事項

Task Schedulerのタスク自体をHiddenにするのではなく、スクリプトホストから子コンソールを非表示指定して起動する。実行ログとWindows APIの読み取りで自然周期の挙動を確認する。
