# ログ出力規格

更新日：2026-12-14 / 対象：CLI初版と自動更新

## 出力先と形式

- 作業ディレクトリ配下の `logs/wallpaper-dashboard.jsonl` に出力する。
- UTF-8、BOMなし、1行1レコードのJSON Lines形式とする。
- 各レコードは `timestamp`, `level`, `event`, `run_id`, `pid`, `command`, `message` を持つ。
- `timestamp` はUTCのRFC 3339形式（ミリ秒あり、末尾 `Z`）。レベルは `DEBUG`, `INFO`, `WARN`, `ERROR`。
- JSON文字列として有効にエスケープし、レコード途中で改行しない。
- 1回のプロセス実行に1つの `run_id` を割り当てる。`pid` と開始時刻から構成する。

例：

```json
{"timestamp":"2026-12-13T14:15:16.123Z","level":"INFO","event":"command.started","run_id":"20261213T141516123Z-4242","pid":4242,"command":"render","message":"command started"}
```

## 必須イベント

すべての起動について、通常モードでも以下をファイルに必ず記録する。

- `command.started`（`INFO`）— 実行コマンドを開始した。
- `command.completed`（`INFO`）— 正常終了した。`message` に `exit_code=0` を含める。
- `command.failed`（`ERROR`）— 失敗終了した。`message` に原因を記録し、終了コードは1。

一度の実行につき、終了イベントは `command.completed` または `command.failed` のどちらか1つとする。ロガー初期化自体が失敗した場合はコマンドを実行せず、標準エラーに理由を出す。

次の処理イベントは通常モードでも記録する。

- `wallpaper.apply.completed`（`INFO`）— Windowsが返す現在壁紙パスが出力画像の絶対パスと一致した。`verified_path`を含める。
- `wallpaper.apply.failed`（`ERROR`）— 壁紙設定APIが拒否したか、読み戻したパスが一致しなかった。
- `wallpaper.update.skipped`（`INFO`）— 正規化した描画モデルと描画形式版が前回と同じで、出力画像のサイズ・更新時刻も一致し、Windowsの現在壁紙パスも出力画像を指すため再描画・再適用を省略した。詳細に `render_model_unchanged=true verified_current_wallpaper=true` を含める。時刻経過でSTALE状態が変われば描画モデル署名も変わる。
- `wallpaper.state.write.failed`（`ERROR`）— 適用後の重複実行防止用状態を書き込めなかった。壁紙適用自体の結果は別イベントで判定する。
- `schedule.install.completed`、`schedule.status.completed`、`schedule.remove.completed`（`INFO`）— スケジュール操作が完了した。
- `data.refresh.completed`（`INFO`）— 天気/ニュース取得とJSON v2の置換が完了した。`weather_days`, `news_items`, `output` のみを含め、見出し本文やAPIキーを記録しない。
- `data.schedule.install.completed`、`data.schedule.status.completed`、`data.schedule.remove.completed`（`INFO`）— 日次データ取得タスクの操作が完了した。

## デバッグモード

`init`, `render`, `update`, `install-schedule` の後ろに `-debug` または `--debug` を指定すると詳細ログを有効にする。

- `DEBUG`イベントをファイルに追加し、同じJSON行を標準エラーにも出力する。
- 設定読込・描画・壁紙適用の開始／完了を記録する。描画寸法と処理時間などの運用情報を含める。
- 日次取得ではprovider名と取得件数を記録する。URL、APIキー、応答本文、取得した見出しは記録しない。
- 設定の表示文字列や色などの値そのものはログに記録しない。
- 通常モードでは詳細イベントを出さない。必須イベントは常にファイルに記録する。

## ローテーション

- アクティブログの上限は1 MiB（1,048,576 bytes）。次の1行を追加すると上限を超える場合、追加前にローテーションする。
- 保存先は `wallpaper-dashboard.jsonl.1` から `.3`。`.3` を削除し、`.2`→`.3`、`.1`→`.2`、現行→`.1` の順に移動する。
- 現行と最大3世代を保持する。ローテーション後に新しい現行ログへ追記する。
- 毎分の壁紙更新と毎時のデータ更新が同時に書くことがあるため、サイズ確認・ローテーション・追記の間は名前付きミューテックス `Local\wallpaper-dashboard-log` を持つ。5秒待っても取れないときは、記録を失うよりはと、そのまま書く。2026-12-16に12プロセス同時実行で全行がJSONとして読めることを確認した。
- ログディレクトリまたはファイルへ書けない場合、記録要件を満たせないため処理を開始せず、標準エラーで失敗を知らせる。

## 運用と安全性

- 作業ディレクトリはログ置き場を決めるために使う。タスクスケジューラから起動する場合も、作業フォルダーをアプリのデータフォルダーに設定する。
- ログにはコマンド名、イベント、エラー原因などを記録する。ダッシュボードの表示内容は記録しない。
- ログに秘密情報を渡さない。ファイルアクセスエラーなどOSが返すメッセージにはパスが含まれる場合がある。
