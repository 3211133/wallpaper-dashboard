# TASK-014: Bluetooth battery gauge icon

- 状態: Done (2026-12-15)
- 優先度: P2
- 着手日: 2026-12-15
- 依頼: UTFに登録された文字に頼らず、battery残量をアイコンでも見せる。

## 完了条件

- BMP描画コードでbattery outline/terminal/fillを描き、Unicode emoji/font fallbackに依存しない。
- 低/中/十分の残量を色とfill量で区別し、名称/数値の読みやすさを維持する。
- 単体テスト、release build、適用画像の目視を完了する。

## 実装記録

BMP上に電池枠・端子・残量fillを直接描画。20%以下は赤、21〜50%は黄、51%以上はレイアウトaccent色。`cargo test --offline`は34件すべて成功。release版を定期タスク経由で反映し、Task Scheduler Last Result `0`と壁紙パス読み戻し成功を確認した。
