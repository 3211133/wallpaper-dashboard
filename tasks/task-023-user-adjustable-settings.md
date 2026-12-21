# TASK-023: リリース版のまま、使う人が変えたくなる調整をファイルでできるようにする

- 状態: Done
- 優先度: P1
- 着手日: 2026-12-21
- 完了日: 2026-12-21
- 依頼: 「ビルド済み実行ファイルでユーザーがやりたくなるであろう調整は全て出来るべき」。文言、週の始まり、表示するドライブ、時計と日付の書式、アイコンの色、祝日、気温の単位などがコードに直接書かれていた。

## 決めたこと

- 見た目はレイアウトXML、運用の値はiniに置く。どれも今までの値を既定にし、何も書かなければ見た目は変わらない。
- 表示言語の切り替えと、新しい種類の欄（自由な文字、背景画像など）は扱わない。前者は取得と判定の段階から日本語で、後者は調整ではなく機能の追加のため。

## 結果

- レイアウトXML（`layout-v2.xsd` に全属性と既定値を記載）:
  - 文言：`system` の `cpu-label` `memory-label` `disk-label`（`{drive}`）`uptime-label`、`sky` の `rain-label` `sunrise-label` `sunset-label` `moon-names`（9つ）、`news` の `empty-text` `stale-text`、`week` の `more-text`（`{n}`）。空なら出さない。
  - `system` の `items`（項目と順番）と `drives`（出すドライブ）。
  - `wallpaper` の `week-start`（`sunday` / `monday`）。
  - `clock` の `date-format` / `time-format`（12時間表示も可）。`pixel` で描けない文字はエラーにする。ドット文字に A・P・M を足した。
  - `wallpaper` の `icon-sun` `icon-cloud` `icon-dark-cloud` `icon-rain` `icon-snow` `icon-fog` `icon-moon`。
- `dashboard.ini`：`holidays=japan|none` と、自分の休日 `holiday=YYYY-MM-DD 名前`（複数行、名前は省略可）。
- `data-sources.ini`：`temperature_unit=celsius|fahrenheit`、`stale_after_hours`（1〜720、既定36）。
- 天気を出す日数は新しい設定を作らず、取得側の2週間の切り捨てをやめて全予報日を残し、出す週はレイアウトの `<week weather>` で決めるようにした。
- データは週の始まりがどちらでも3週間がそろう範囲（22日、日曜は27日）を取る。JSON v2の `days` の上限を27件にした。
- 既定のままの描画が、変更前の実行ファイルと1ピクセルも違わないことを確認した。全設定を変えたプレビュー、書き間違い7種類のエラー、華氏での実取得を確認した。テストは97件。
- 確定版レイアウト（`layouts/calendar-dashboard.compiled.xml`）は作り直していない。新しい属性はすべて既定値で補うので今のままで読め、作り直すと配置前の本番の実行ファイルが読めなくなるため。
