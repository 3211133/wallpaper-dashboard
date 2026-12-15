# TASK-004: JSONデータ入力と動的項目を実装

- 状態: Done
- 優先度: P1
- 関連Issue: [ISSUE-003](../issues/issue-003-data-sources.md), [ISSUE-005](../issues/issue-005-layout.md)
- 着手日: 2026-12-13
- 完了日: 2026-12-14
- 依存: [TASK-003](task-003-json-layout-contract.md)

## 作業

1. `docs/archive/data-input-v1.md` のスキーマに基づくJSON読込・検証を実装する。
2. CLIの `--data <path>` と既定パスをコマンド仕様に追加する。
3. サンプルJSONの複数項目をBMPに描画する。
4. `unknown`, `error`, `stale` の表示と入力欠損時のエラーを定める。
5. JSONが不正な場合に非ゼロ終了し、必須ログとdebug詳細を出す。

## 完了条件

- サンプルJSONからBMPを生成できる。
- 入力のスキーマバージョン、必須項目、重複ID、時刻、項目数を検証する。
- 既存の `dashboard.ini` はレイアウト設定として保ち、JSONは表示値として分離する。
- ログには表示値を記録しない。

## 結果

`src/data.rs` に依存なしJSON解析・スキーマ検証を実装し、`render` と `update` に任意の `--data <path>` を追加。項目、状態、古さ、補助説明を描画し、表示値をログへ記録しないことを確認した。

リリースビルドとサンプルJSONからのBMP生成に成功。`tools/verify-data-input.ps1` で未知バージョン、重複キー、不正JSONがすべて終了コード1となり、各実行に `command.failed` が1件だけ記録されることを確認した。
