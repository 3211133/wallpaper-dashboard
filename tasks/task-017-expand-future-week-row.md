# TASK-017: 来週・再来週の下段を高くする

- 状態: Done
- 優先度: P1
- 着手日: 2026-12-16
- 完了日: 2026-12-16
- 依頼: 来週・再来週の下段を現在より高くする。
- 配置案: 今週50%、来週・再来週の下段50%。未来週は半幅ずつ横並び。

## 完了条件

- 下段がカレンダー領域の高さ50%を使用する。
- 今週は上段50%で全幅表示し、来週・再来週は各半幅で横並びにする。
- 3週分、天気、予定とニュース欄に欠落/重なりがない。
- 単体テスト、release build、previewと適用済み壁紙を確認する。

## 結果

- 今週をカレンダー高さの50%、来週・再来週の下段も50%高で横並びにした。
- 50/50 geometry testを更新し、35/35テスト成功。
- XML/IRを再生成し、renderer format version 11でrelease buildを作成。
- previewと適用済み画像に欠落/重なりなし。
- Task Scheduler Last Result `0`、`wallpaper.apply.completed`、`command.completed exit_code=0`を確認。
