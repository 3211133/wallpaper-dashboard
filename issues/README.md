# Issues / 将来課題

今すぐ着手するタスクではないが、実用化・拡張のタイミングで検討する課題を管理する。次に進める作業は [tasks/README.md](../tasks/README.md) に置く。

## 一覧

| ID | 優先度 | 状態 | 内容 |
|---|---|---|---|
| [ISSUE-001](issue-001-multimonitor.md) | P2 | Done | モニターごとにその解像度で描いて設定（`wallpaper_mode=single` で1枚に戻せる） |
| [ISSUE-002](issue-002-scheduler.md) | P1 | Done | 定期実行とスリープ復帰後の実行を確認 |
| [ISSUE-003](issue-003-data-sources.md) | P1 | Done | 表示データの形式と取得元 |
| [ISSUE-004](issue-004-japanese-text.md) | P2 | Done | 日本語・任意フォントの描画（DotGothic16を同梱） |
| [ISSUE-005](issue-005-layout.md) | P2 | Done | 制限付きXMLのレイアウト定義と版付きIRへのコンパイル |
| [ISSUE-006](issue-006-performance.md) | P2 | Done | 表示値ベースの差分判定、実機性能測定、PNG出力 |
| [ISSUE-007](issue-007-runtime-paths.md) | P2 | Done | データフォルダーで設定・画像・ログの場所を決める（作業フォルダーに依存しない） |
| [ISSUE-008](issue-008-concurrent-logging.md) | P2 | Done | 多重起動時のログ追記・ローテーション整合性 |
| [ISSUE-009](issue-009-json-parser-library.md) | P3 | Done | JSON読込をserde_jsonに置き換え |
| [ISSUE-010](issue-010-scheduled-console-window.md) | P2 | Closed | 非表示ランチャーで定期実行の黒画面とフォーカス移動を解消 |
| [ISSUE-011](issue-011-bluetooth-battery-provider-coverage.md) | P2 | Done | 手元の5台で対応範囲を確認。入りきらないときは残量の少ない機器を優先 |
| [ISSUE-012](issue-012-large-module-maintainability.md) | P3 | Done | `cli` と `data/refresh` を責務ごとに分割 |

## 運用

- 状態は `Open`, `In Progress`, `Blocked`, `Done` のいずれか。
- 優先度は `P1`（実用化の前に必要）、`P2`（次の拡張候補）、`P3`（性能や利便性の改善）。
- 着手するときは `tasks/` に作業項目を作り、完了条件を置く。実装で解決したらIssueに結果と完了日を書き、一覧を更新する。
- ここに記載した順番は優先順位を示す。P1項目でも、未解決の適用権限問題などタスク側のブロッカーを先に扱う。
