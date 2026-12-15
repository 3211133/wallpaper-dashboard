# TASK-018: 今週50%・未来週25%の独立高さ

- 状態: Done
- 優先度: P1
- 着手日: 2026-12-16
- 完了日: 2026-12-16
- 依頼: 今週を高さ50%、来週/再来週をそれぞれ高さ25%にして、今週の面積を各未来週の4倍にする。

## 完了条件

- XML/IRで今週高と未来週高を個別に指定できる。
- 来週/再来週は半幅で、カレンダー領域の最下部へ揃う。
- 今週の面積と各未来週パネル面積が約4:1になる。
- 現在週/未来週の間に残り高さを確保し、ニュース等と重ならない。
- compiler/IR/geometry test、release build、preview、適用済み壁紙を確認する。

## 結果

- XML/IRで今週50%、未来週25%を個別指定できるようにした。旧XMLはfuture-week-share省略時に残り高さを使う。
- IRをversion 2へ上げ、合計高さが100%を超えない検証を追加。
- 37/37テスト成功、layout compileとrelease build成功。
- preview/適用後の画像で、今週の面積が各未来週の約4倍、未来週がカレンダー最下部に揃うことを確認。
- Task Scheduler Last Result `0`、`wallpaper.apply.completed`、`command.completed exit_code=0`を確認。
