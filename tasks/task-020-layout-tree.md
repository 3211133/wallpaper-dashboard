# TASK-020: レイアウトを行/列の入れ子とweightへ作り直す

- 状態: Done
- 優先度: P1
- 着手日: 2026-12-16
- 完了日: 2026-12-16
- 依頼: v1 XMLでは「上から1:2:1:2の高さ」のような比率指定すら難しく、TASK-015〜019のように高さを変えるたびにRustの修正が必要だった。

## 結果

- XML v2：`<row>` / `<column>` の入れ子、`weight` による比率配分、`gap` / `padding`、部品 `battery` / `clock` / `week offset=0..2` / `news` / `spacer`。仕様は [docs/layout-source-v2.md](../docs/layout-source-v2.md)。
- カレンダー内部の固定配置（`calendar_week_regions`）を削除した。各週は独立した部品として描画する。
- 確定版は key=value のIRをやめ、正規化したXML `layouts/calendar-dashboard.compiled.xml` にした。
- `render --layout <xml>` で、確定前のXMLをプレビューできる。
- 1:2:1:2 は weight を `1,2,1,2` にするだけで描画できることをプレビューで確認し、既定レイアウトを上から 1:2:1:2（上段・今週・来週/再来週・ニュース）に切り替えた。
- テスト、リリースビルド、定期タスクでの壁紙反映を確認した。
