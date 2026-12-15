# TASK-001: 壁紙適用のアクセス拒否を調査

- 状態: Done（2026-12-14）
- 優先度: P1
- 関連Issue: [ISSUE-002](../issues/issue-002-scheduler.md)
- 着手日: 2026-12-13

## 結果（2026-12-14）

- `cargo run --release --offline -- update` が終了コード0で完了した。
- `wallpaper.apply.completed` にWindowsから読み戻した `\\?\C:\Users\sempa\Documents\desktop-background\wallpaper.bmp` が記録され、生成BMPとの一致を確認した。
- その後の `update` では `wallpaper.update.skipped` が記録され、変更がない場合に再適用を避ける動作も確認した。
- 手動PowerShellヘルパーを実行する必要はなくなった。以前のアクセス拒否は当時の試行結果として以下に残す。

## 背景

`cargo run --release --offline -- update` は `SystemParametersInfoW` から `アクセスが拒否されました (os error 5)` を受け、壁紙を変更できなかった。BMP生成は成功する。

## 調査結果

- アプリからの `update` は `SystemParametersInfoW` で `アクセスが拒否されました (os error 5)`。
- シェル実行プロセスはSession ID 1で、同じプロセス一覧から `explorer.exe` を確認できなかった。Computer Useでは対話デスクトップと設定画面を確認できたため、シェル実行環境と対話デスクトップの境界が異なる可能性が高い。
- Windows設定の画像選択ダイアログは `PickerHost.exe` の所有ウィンドウとして表示されたが、Computer Useの対象ウィンドウ一覧には出ず、選択操作が対象外ウィンドウとして拒否された。ユーザーがダイアログを閉じた。画像選択・壁紙適用は完了していない。
- 2026-12-14に現在のリリースアプリで再実行した。`wallpaper.bmp` の生成後に `SPI_SETDESKWALLPAPER` がerror 5となり、`wallpaper.apply.failed` と `command.failed` が記録された。
- Task SchedulerのPowerShell/CIM接続は拒否され、`schtasks /Query` は「The network address is invalid」。Task Scheduler COMの接続も `0x80070005` で拒否されたため、対話トークンによる起動はできなかった。
- `SPIF_SENDCHANGE`だけを使うSPI_SETもアクセス拒否。HKCUの壁紙値への書き込みも拒否され、現在の値 `D:\desktop.paint` は変更されていない。
- Windows 8以降の `IDesktopWallpaper` APIを使う適用・読み戻しスクリプトも作成したが、COM class factoryの有効化が `0x80070005` となり、壁紙を読む前に停止した。
- ユーザーが通常のPowerShellからスクリプトを直接実行した際も、ExecutionPolicyで拒否され、ヘルパーの起動前に停止した。ポリシーの恒久変更は行わず、次は子プロセスに限定した `-ExecutionPolicy Bypass` を試す。
- 2026-12-14に `SPI_GETDESKWALLPAPER` で現在値 `D:\desktop.paint` を読み取れた。対象BMP `C:\Users\sempa\Documents\desktop-background\wallpaper.bmp` は存在する（6,220,854 bytes）。
- 管理シェルで子プロセス限定 `-ExecutionPolicy Bypass` を付けて再試行したところExecutionPolicyは通過したが、初回のCOM `GetWallpaper()` で `0x80070005 E_ACCESSDENIED`。`SetWallpaper()` より前に停止し、前後のSPI_GETはともに `D:\desktop.paint`。壁紙変更は発生していない。

## 作業

1. シェルのユーザーとSession ID、Explorer有無、Windowsの現在壁紙パスを確認する。完了。
2. Task Scheduler、SPI_SET、レジストリ、`IDesktopWallpaper`の非GUI経路を試す。管理シェルでは権限拒否となった。
3. 通常PowerShellでのスクリプト実行と、子プロセス限定 `-ExecutionPolicy Bypass` を確認する。ExecutionPolicyは通過したが、COM class factoryが `0x80070005` を返し、適用前に停止した。
4. リリースアプリからの適用とWindowsの読み戻しが成功したため、このタスクを完了する。PowerShellヘルパーは診断用のまま保持する。

## 完了条件

- ユーザーセッションでアプリが壁紙を適用し、Windowsが返すパスが生成画像と一致する。または自動適用を妨げるWindowsポリシー／権限と、安全な対処方法が特定されている。
- 失敗時も生成済み画像が残り、ログに原因が分かるイベントが記録される。

## 完了確認

このタスクの完了条件である生成BMPの適用と、Windowsが返す現在壁紙パスとの一致を確認した。定期起動やスリープ復帰の検証は関連タスクの [TASK-005](task-005-scheduled-auto-update.md) で継続する。
