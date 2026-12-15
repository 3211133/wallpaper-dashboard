# Bluetooth機器の残量表示

左上へBluetoothヘッドホン・キーボードの名前と電池割合を表示する機能を実装しました。現在Windowsが残量を報告している2台をrelease版で読み取り、画像へ出せることを確認しました。

各行には絵文字フォントに依存しない電池残量ゲージも追加しました。20%以下は赤、21〜50%は黄、51%以上はアクセント色で表示します。

定期タスクから壁紙へ反映し、Task Schedulerの最終結果`0`とWindows壁紙パスの読み戻し成功を確認しました。表示は[適用済み画像](../wallpaper.bmp)でも確認できます。未対応機器向けの追加調査は[ISSUE-011](../issues/issue-011-bluetooth-battery-provider-coverage.md)に残しています。
