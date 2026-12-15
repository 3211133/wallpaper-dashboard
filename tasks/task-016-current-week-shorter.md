# TASK-016: 今週75%・未来週25%の高さ配分にする

- 状態: Done
- 優先度: P1
- 着手日: 2026-12-15
- 完了日: 2026-12-15
- 依頼: 今週75%・来週/再来週の下段25%の高さ配分にする。

## 完了条件

- カレンダー領域の上段75%に今週を全幅で表示する。
- 残り25%に来週・再来週を高さ均等、幅半分ずつで横並びに表示する。
- 週の日付、天気、予定とニュース欄が欠けず、互いに重ならない。
- 25/75の高さ配分を単体テストで確認する。
- XML/IRを再生成し、release buildと適用済み画像を確認する。

## 結果

- 今週をカレンダー高さの75%、来週・再来週をそれぞれ残り25%の高さで横並びにした。
- renderer share validationは20〜80%。75/25 geometry testを更新し、35/35テスト成功。
- XML/IRを再生成し、renderer format version 10でrelease buildを作成。
- previewおよびTask Scheduler適用画像を確認し、他領域との欠落/重なりなし。
- Task Scheduler Last Result `0`、`wallpaper.apply.completed`、`command.completed exit_code=0`を確認。

