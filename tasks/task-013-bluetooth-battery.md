# TASK-013: Bluetooth機器のバッテリー表示

- 状態: Done (2026-12-15)
- 優先度: P1
- 着手日: 2026-12-15
- 依頼: 接続中のBluetoothヘッドホンとキーボードの残量を左上へ表示する。

## 完了条件

- Windowsが報告する、接続中Bluetooth機器の名称と0〜100%の電池割合を読み取る。
- calendar v2の左上に機器ごとの行を描き、対象機器がない場合は固定タイトルとパネルを表示しない。
- update fingerprintに機器名と割合を含め、残量変化が次回更新に反映される。
- providerと表示行の単体テスト、Windows向けbuildを完了する。
- 取得方式、機器依存の制約、実機確認の未実施を文書化する。

## 実装記録

Windows PnPから接続中Bluetooth機器のbattery percentageを読むproviderを実装し、名称と割合を左上へ描画した。実データ2件が出ることをrelease renderで確認し、定期タスクの実行・壁紙パス読み戻しも成功した。単体テスト33件、Windows向けcheck/release buildも成功。

初版が対応するのはWindowsがPnP battery propertyとして残量を公開している機器。ほかの機器への対応範囲は[ISSUE-011](../issues/issue-011-bluetooth-battery-provider-coverage.md)に記録する。
