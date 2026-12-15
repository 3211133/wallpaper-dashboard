# TASK-003: JSONデータ入力の契約を決める

- 状態: Done
- 優先度: P1
- 関連Issue: [ISSUE-003](../issues/issue-003-data-sources.md), [ISSUE-005](../issues/issue-005-layout.md)
- 着手日: 2026-12-13
- 完了日: 2026-12-13

## 背景

現在表示できるのは `dashboard.ini` に固定された文字列。自動データ連携に進む前に、データ取得と描画をつなぐ入力形式を決める必要がある。

## 作業

1. 初版で表示したいデータ項目と必須／任意項目を決める。
2. JSONスキーマのバージョン、取得時刻、欠損・古さ・エラー状態を定める。
3. 外部接続なしで使えるサンプルJSONを作る。
4. 既存の設定ファイルと役割を整理し、どちらがレイアウト、どちらが表示データを持つか決める。

## 完了条件

- `docs/` に入力仕様とサンプルがあり、実装タスクへ切り出せる。
- 実データ取得APIの選定はこの作業から分離されている。

## 結果

スキーマとサンプルを [docs/data-input-v1.md](../docs/archive/data-input-v1.md) と [examples/dashboard-data-v1.json](../docs/archive/data-input-v1.md) に定義した。実際のJSON読込・描画は [TASK-004](task-004-json-input-reader.md) に切り出した。
