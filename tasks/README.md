# Tasks / 次に進める作業

現在の実装を動作・運用可能にするため、着手順に並べた作業を管理する。まだ着手していない項目は `Todo`、作業中は `In Progress`、外部条件待ちは `Blocked`、完了後は `Done` とする。将来の機能案は [issues/README.md](../issues/README.md) に分けてある。

## 作業キュー

| ID | 状態 | 優先度 | 作業 |
|---|---|---|---|
| [TASK-001](task-001-wallpaper-access-denied.md) | Done | P1 | アプリから壁紙を適用し、Windowsの読み戻しパス一致を確認 |
| [TASK-002](task-002-log-rollover-validation.md) | Done | P1 | ログ仕様のローテーション境界・世代数・JSONLを確認 |
| [TASK-003](task-003-json-layout-contract.md) | Done | P1 | 次の機能実装に先立ち、JSONデータ入力スキーマとサンプルを決める |
| [TASK-004](task-004-json-input-reader.md) | Done | P1 | バージョン付きJSONデータを読み、壁紙に動的項目を描画する |
| [TASK-005](task-005-scheduled-auto-update.md) | Done | P1 | 定期自動起動、変更の適用、スリープ復帰後の実行を確認 |
| [TASK-006](task-006-render-view-fingerprint.md) | Done | P1 | 可視表示モデルに基づいて再生成要否を判断し、STALEの時間遷移を反映する |
| [TASK-007](task-007-clock-update.md) | Done | P1 | 時計表示を先行し、定期生成・壁紙反映を確認する |
| [TASK-008](task-008-hide-scheduled-console.md) | Done | P1 | 定期実行の黒画面とフォーカス移動を解消する |
| [TASK-009](task-009-calendar-dashboard-layout.md) | Done | P1 | 3週間カレンダー・天気・予定・ニュース欄を描画する |
| [TASK-010](task-010-layout-source-compiler.md) | Done | P1 | 編集しやすいXMLレイアウトを版付きIRへ変換し、描画をデータから分離する |
| [TASK-011](task-011-json-data-provider.md) | Done | P1 | 実行ごとに差し替えられるJSONデータprovider境界を実装する |
| [TASK-012](task-012-weather-news-daily-batch.md) | Done | P1 | 天気/NHKニュースRSSを日次取得してJSON v2を生成し、実スケジュールへ接続する |
| [TASK-013](task-013-bluetooth-battery.md) | Done | P1 | 接続中Bluetoothヘッドホン/キーボードの残量を左上に表示する |
| [TASK-014](task-014-battery-gauge-icon.md) | Done | P2 | Unicode絵文字に依存しないbattery gaugeアイコンを追加する |
| [TASK-015](task-015-future-weeks-side-by-side.md) | Done | P1 | 来週と再来週をカレンダー下段に半幅で横並びにする |
| [TASK-016](task-016-current-week-shorter.md) | Done | P1 | 今週75%・未来週25%の高さ配分へ調整する |
| [TASK-017](task-017-expand-future-week-row.md) | Done | P1 | 来週・再来週の下段をカレンダー領域の50%高にする |
| [TASK-018](task-018-calendar-area-ratio.md) | Done | P1 | 今週50%・来週/再来週25%の高さを個別に指定する |
| [TASK-019](task-019-expand-future-week-height.md) | Closed | P1 | 4:1面積比を維持して未来週の下段を高くする（TASK-020で置き換え） |
| [TASK-020](task-020-layout-tree.md) | Done | P1 | レイアウトXMLを行/列の入れ子とweight比率へ作り直す |
| [TASK-021](task-021-optional-weather-news.md) | Done | P1 | 天気とニュースを止められるようにし、取得元を互いに独立させる |
| [TASK-022](task-022-release-zip-contents.md) | Done | P1 | リリースのzipに、使う人に要るものだけを入れる |
| [TASK-023](task-023-user-adjustable-settings.md) | Done | P1 | リリース版のまま、使う人が変えたくなる調整をファイルでできるようにする |

## 更新ルール

- 作業開始時に状態を `In Progress` にし、着手日を書く。
- 完了条件を満たしたら完了日・結果を記入し、この一覧を更新する。
- 外部ポリシーや権限などで進められない場合は `Blocked` にして、必要な条件を具体的に書く。
- 新しい後回し項目は `issues/` に登録し、すぐ行う作業に選んだものだけを `tasks/` に移す。
