# TASK-010: XMLレイアウトソースとコンパイル済みIR

- 状態: Done (2026-12-15)
- 優先度: P1
- 関連Issue: [ISSUE-005](../issues/issue-005-layout.md)、[ISSUE-003](../issues/issue-003-data-sources.md)
- 設計: [レイアウトソース v1](../docs/layout-source-v2.md)、[画像生成パイプライン](../docs/rendering-pipeline.md)
- 元画面ラフ: [プレゼンテーション1.png](../docs/archive/プレゼンテーション1.png)

## 目的

レイアウトをRustの描画関数から分離する。人が編集するXML風ソースをRustで検証し、実行時に機械的に読み込める版付きIRを作る。定期更新ではIRと動的JSON、現在時刻からBMPを生成し、既存のWindows適用処理へ渡す。

## 実装範囲

- 独自HTML/CSSエンジンは作らず、`header`、`clock`、`calendar`、`news` の小さなXML文法を実装する。
- 画面座標と文字サイズは百分率で記述し、色・重複・範囲・必須要素・属性を検証する。
- `compile-layout` がXMLを一度コンパイルし、決定的なUTF-8 `key=value` IRを書き出す。
- `render` / `update` はIRを読み、現在のJSON v2・時計表示を合成する。更新署名にIRを含める。
- JSON v1の既存項目パネルは互換描画経路として維持する。
- 既定IRを定期タスクの作業フォルダーから解決し、既存の非表示起動、壁紙適用、読み戻し確認を保つ。

## 今回は対象外

外部データ取得・データ生成器、完全なHTML/CSS、レイアウトGUI、静的背景画像キャッシュ、PNG、複数モニター、任意の複数レイアウト選択。データ取得はISSUE-003、性能とキャッシュはISSUE-006および後続Issueで扱う。

## 完了条件

- 同梱XMLをRustコードを変えずに編集でき、`compile-layout` が版付きIRを生成する。
- 未知要素や不正な配置はファイル名・行・列付きで失敗し、既存IRを破損しない。
- IRとJSON v2から1920x1080および1024x768のBMPを生成でき、日本語・時計・21日分カレンダー・ニュースに重なりがない。
- JSON v1の従来表示が継続する。
- 百分率・XML構文・IR往復の単体テストが追加され、`cargo test --offline` が通る。
- リリース版の自然周期タスクで壁紙再生成・適用・パス読み戻し・アプリ終了コード0を確認する。Task Scheduler/CIMのLast Result照会はこの実行環境から拒否された。黒いコンソールとフォーカス移動を再発させない。
- `main.rs` はモジュール起動とログの責務に保ち、XMLパーサー、IR、描画配置を別モジュールにする。

## 手順

1. XML/IR契約とエラールールをdocsへ確定する。
2. XMLパーサーとIR入出力、`compile-layout` コマンドを実装する。
3. カレンダー描画をIRの座標・スタイルに接続し、既存JSON v1を保つ。
4. Releaseビルド、サンプル生成、別解像度表示、自然周期の適用を確認して資料を更新する。

## 完了結果

- `layouts/calendar-dashboard.xml` を人が編集し、`compile-layout` が `layouts/calendar-dashboard.ir` を生成する。
- カレンダー表示がIRの領域・配色・文字サイズを読み、既存JSON v2とローカル時計を合成する。JSON v1互換表示もexit 0で確認。
- 9件の単体テスト、オフライン型検査とRelease buildが通った。16:9/4:3プレビューで21日分の日本語表示とニュースに重なりなし。
- 定期タスクが01:59:43/02:00:43/02:11:43 JSTに自然起動し、`wallpaper.apply.completed` の読み戻しパスが `wallpaper.bmp` と一致、各回 `command.completed exit_code=0`。実壁紙の時計も02:00。
- `schedule-status` とPowerShell ScheduledTasksの結果照会はアクセス制限エラーとなった。アプリ側の自然実行・壁紙反映ログは確認済み。
