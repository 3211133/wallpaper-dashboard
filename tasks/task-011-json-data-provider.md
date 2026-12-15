# TASK-011: JSONデータ供給元の境界

## 状態

Done（2026-12-15）

## 目的

描画コードがデータ取得方法に依存しないよう、既存のJSON v1/v2入力を共通readerの前にprovider境界として分離する。初版ではJSONファイルとデータなしの2経路を扱い、後から外部データ源を接続できる形にする。

## 設計

- [JSON data provider v1](../docs/archive/data-provider-v1.md) に境界、失敗規則、テスト単位を定義した。
- providerはJSONテキストだけを供給し、readerが `DataSnapshot` へ正規化する。
- `--data` は実行ごとに再読込する。引数がないときはプレースホルダーを使う。
- 時計、コンパイル済みレイアウト、描画、OSへの壁紙適用はproviderの責務にしない。
- 外部サービスと認証はISSUE-003で接続先を決めた後に実装する。

## 完了条件

- [x] file/empty providerと共有JSON readerを別モジュールで実装する。
- [x] JSON v1/v2の互換性を保ち、取得失敗や不正JSONを適用成功として扱わない。
- [x] providerとreaderの単体テストを追加する。
- [x] README、provider仕様、TASK/ISSUEの状態を実装結果に合わせる。
- [x] オフラインの単体テスト、check、release buildが成功する。
- [x] サンプルJSONによる描画が成功する。

## 実施結果

`src/data_provider.rs` にfile/empty providerと共有readerを実装し、`src/data.rs` はJSON文字列の構文解析・スキーマ検証を担当するよう分離した。CLIは `--data` 指定時にファイルを毎回読み直す。v1/v2の後方互換を維持し、読み込み/parse失敗時はrender/updateを止める。

検証結果: `cargo test --offline` は17件成功、`cargo check --offline` と `cargo build --release --offline` 成功。ReleaseからJSON v1/v2両方のプレビューBMPを生成した。外部APIや認証情報は未接続で、ISSUE-003に残す。
