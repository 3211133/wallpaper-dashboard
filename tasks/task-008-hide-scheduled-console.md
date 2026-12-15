# TASK-008: 定期実行の黒画面とフォーカス移動を解消

- 状態: Done (2026-12-15)
- 優先度: P1
- 関連Issue: [ISSUE-010](../issues/issue-010-scheduled-console-window.md)
- 着手条件: [TASK-007](task-007-clock-update.md) の時計更新と壁紙反映を確認した後

## 目的

周期タスク起動時に一瞬出る黒い画面と、操作中アプリからフォーカスを奪って入力・作業を中断させる問題を解消する。

## 進め方

1. Task Schedulerがコンソール版EXEを直接起動していることを確認した。
2. `C:\Windows\System32\wscript.exe` が存在することを確認した。定期Actionのみを同期実行するVBScriptラッパーへ向け、`WScript.Shell.Run(..., 0, True)` で子のコンソールを非表示にする。手動CLIは従来どおり直接実行する。
3. ラッパーは作業ディレクトリを設定し、CLIの終了コードをTask Schedulerへ返す。アプリのJSONL必須ログと壁紙パス読み戻しは既存CLIに任せる。
4. ビルド後にタスクを更新し、登録Actionと自然周期実行のログ・読み戻し・最終結果を確認する。実デスクトップのフォーカス保持も、可能な非GUI手段で検証する。

## 方式選定

WSHはWindows標準のスクリプトホストで、この端末の `System32\wscript.exe` の存在を確認した。Task Schedulerの `Hidden` 設定だけでは子プロセスのウィンドウ表示を制御しないため、ウィンドウスタイルを `0`（非表示）に指定して待機するラッパーを使う。ラッパーや子プロセスが起動しない場合もTask SchedulerのLast Resultに失敗を返す。タスクの直接起動は、新方式の登録成功まで維持する。

## 完了条件

- 黒い画面が表示されず、実行前のアプリがフォーカスを保ち、操作が中断されない。
- Task Schedulerの結果・JSONLログ・壁紙パス読み戻しで各実行を確認できる。
- 手動CLIの標準出力・標準エラーは従来どおり使える。

## 実績

- Task Scheduler Actionを `wscript.exe //B //NoLogo` と `tools/run-hidden-update.vbs` に変更した。VBScriptは作業フォルダーを設定し、既存CLIを `WScript.Shell.Run(..., 0, True)` で非表示・同期実行して子プロセスの終了コードを返す。手動CLIは変更していない。
- 00:07:42〜00:22:43 JSTの自然周期起動で、壁紙生成・読み戻し・`command.completed exit_code=0` を複数回確認した。Task SchedulerはEnabled、直近Last Result `0`。
- 75秒間のProcess API観察ではwscript/アプリのウィンドウと可視コンソールホストを検出しなかった。User32のフォアグラウンドHWNDも00:09:43の自然起動時に変化しなかった。
- GUI自動化は使わず、User32/Process APIの読み取りと既存ログで確認した。コマンド・実測値は [implementation-command-log.md](../docs/archive/implementation-command-log.md) のC-202〜C-218に記録した。
