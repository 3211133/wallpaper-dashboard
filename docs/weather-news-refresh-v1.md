# 日次天気・ニュース更新バッチ v1

更新日: 2026-12-15 / 状態: 実装・ライブ更新・自動反映を確認済み

## 目的

外部データ取得を壁紙描画の毎分実行から分離する。1日1回のデータ更新タスクが天気予報と国内ニュースを取得してJSON v2を生成し、既存の壁紙タスクはそのJSONを読むだけにする。

```text
Open-Meteo ──┐
             ├─ refresh-data（日次）─> calendar-dashboard-data-v2.json
NHK RSS ─────┘                              │
                                            └─ update（既存の定期実行）─> PNG/壁紙
```

バッチはRust CLIの `refresh-data` として実装し、Windows同梱の `curl.exe` でHTTPSを呼び出す。APIキーはcurlのコマンド引数に置かず、プロセス間パイプで渡す。既存JSON parserを共有し、Cargo依存を増やさない。ログは既存のJSONL規格と必須イベントに従う。

## データ源

### 天気: Open-Meteo

- Forecast APIへ座標、日次 `weather_code`, `temperature_2m_max`, `temperature_2m_min`、タイムゾーン、`forecast_days=16` を指定する。
- 日本の予報ではOpen-Meteoが気象庁のMSM/GSMを含むモデルを選択する。場所ごとに高解像度の適用モデルを選ぶ仕様。
- APIキー不要。データはCC BY 4.0で、適切な帰属表示とライセンスリンクが必要。壁紙のニュース領域の下端に `Weather: Open-Meteo (CC BY 4.0) · open-meteo.com/license` を表示する。
- 画面は日曜始まりの21日分。天気は今週と来週（先頭14日）だけを保存し、再来週は常に `weather: null` とする。API予報は今日以降しか返さないため、今週の過ぎた日は前回の出力にあった天気を引き継ぐ。予報範囲外や、Open-Meteoが `null` を返した日も `weather: null` とする。

公式資料: [Forecast API仕様](https://open-meteo.com/en/docs), [利用条件](https://open-meteo.com/en/terms), [データライセンス](https://open-meteo.com/en/license)

### ニュース: NHKニュース RSS

- 取得元は `data-sources.ini` の `news_feed`（複数行、先頭が主要フィード）で変えられる。書かなければ以下のNHKのフィードを使う。
- `https://news.web.nhk/n-data/conf/na/rss/cat0.xml` を1日1回取得する。日本語のNHKニュース総合フィード。
- APIキーや利用者登録は不要。RSS 2.0の `<item><title>` から見出しを最大20件保存する。主要ニュース（cat0）を先に並べ、足りない分は社会・政治・経済・国際（cat1/4/5/6）の新しい順から交互に補う。重複は除く。主要フィードの取得失敗は更新全体の失敗とし、補助フィードの失敗はログ（`news.fetch.skipped`）に記録して残りで続ける。記事本文、画像、記事リンクは取得・保存しない。
- XML処理はRSS 2.0で必要な範囲に限定する。コメント、CDATA、標準XML文字参照を扱い、DTD/外部実体は拒否する。RSSの形式変更や不正応答時は更新全体を失敗にし、前回データを残す。
- 個人PCの壁紙へ見出しを表示する用途に限定する。アプリ配布・公開や見出しの再配信へ広げる場合は、NHKの利用条件と見出しの権利を別途確認する。

フィードURL: [NHKニュース RSS](https://news.web.nhk/n-data/conf/na/rss/cat0.xml)。RSS提供状況は変更されることがあるため、接続確認に失敗した場合は前回の生成データを維持する。

## 設定とスケジュール

- 地点設定: 緯度・経度・タイムゾーンを `data-sources.ini` に置く。都市名から座標を決める段階で利用者の地点を設定する。
- ニュース: 追加設定・APIキー不要。NHKニュース RSSを利用する。
- 出力先: `data/calendar-dashboard-data-v2.json`。既存の `--data` file providerが各render/update時に読み直す。
- 日次実行: Task Schedulerに壁紙更新とは別のタスクを登録し、既定は毎日06:00（Windowsローカル時刻）。ネットワーク接続を待ち、逃した実行は可能になり次第1回だけ実行する。画面を出さず、二重実行を避ける。
- 壁紙タスク: 初回のJSON生成が成功した後、既存の毎分更新タスクを `--data data/calendar-dashboard-data-v2.json` で登録し直す。

## JSON生成と失敗時の扱い

- JSON v2の `days` は画面の21日分を含む。既存出力があれば同じ日付の `events` を維持し、新しい日付には空配列を設定する。
- `news` は最大20件、`days[].weather` は最大16日分の日本語表示へ正規化する。描画データの文字数上限、日付重複禁止など既存v2検証に合わせる。
- 出力は同じディレクトリの一時ファイルから原子的に置換する。2026-12-21から取得元（天気・ニュース・カレンダー）はそれぞれ独立し、失敗したものだけ前回の内容を残して他は更新する。失敗があれば終了コードは失敗とし、`generated_at` も前回の値を残す。`weather=off` / `news=off` の取得元には接続せず、その内容を出力に含めない（天気がオフなら `weather_attribution` も書かない）。
- `generated_at` はUTCのRFC 3339、`stale_after_seconds` は36時間（129600秒）。バッチ失敗が続けば壁紙に既存データを残し、36時間後にSTALEを表示する。
- `refresh-data` の開始/成功/失敗は通常モードでもJSONLへ記録する。詳細なAPI別件数などは `-debug` のみ。見出し、APIキー、応答本文はログに出さない。

## 単体テスト

- Open-Meteoのfixture JSONとNHK RSSのfixture XMLを解析し、天気コード・気温・見出しを正規化する。
- 欠落・型違い・不正な日付・空ニュース・想定上限超過を検証する。
- 21日分の出力、既存予定の保持、16日予報後のnull、ニュース3件上限を検証する。
- 取得失敗で出力ファイルが変わらないこと、成功時にatomic replaceすることを検証する。
- APIを呼ぶend-to-end確認は、設定地点を用意して一度実施する。ニュース側にキーは要らない。

## 実装結果

- `refresh-data`、`install-data-schedule`、`data-schedule-status`、`remove-data-schedule` をRust CLIへ追加した。日次タスクは壁紙更新タスクと分離し、画面なしで起動する（2026-12-16にWindows Script Hostから `hidden-launcher.exe` に切り替え）。
- `curl.exe` の設定入力をstdinで渡す。キーを必要としないNHK RSSを取得し、ネットワークエラーには終了コードだけを記録する。
- JSON v2生成時に同じ日の予定を保持し、天気/ニュースの両応答が検証できてからatomic replaceする。失敗時は旧ファイルを残す。
- Open-Meteo帰属をJSON v2の任意 `weather_attribution` に保持し、ニュース領域下端に表示する。
- 天気/NHK RSS fixtureを使う25件の単体テストが成功。RSS parserはCDATA・XML文字参照・重複除外・DTD拒否を検証する。
- 2026-12-21：天気とニュースを `data-sources.ini` の `weather=off` / `news=off` で止められるようにした。どちらかが失敗しても、残りは更新されるようにした。
- 東京駅を仮地点にしてOpen-Meteoの3日予報API応答を確認した。仮地点はignored `data-sources.ini` にあり、後で実地点に置き換えられる。
- キーなしのライブ全体更新で天気16日分・NHKニュース3件をJSON v2へ生成。Task Schedulerの日次06:00更新を登録し、隠しタスクを即時起動して最終結果0と更新ログを確認した。
- 壁紙タスクを1分間隔・生成JSON入力に更新。ニュース更新後にWindowsの読み戻しパスが `wallpaper.bmp` と一致する `wallpaper.apply.completed` を確認した。
- 手動CLIの直接 `update` はこの実行環境ではアクセス拒否になったが、対話ユーザーセッションの非表示Task Scheduler経由では適用できた。

## 着手に必要な利用者設定

1. 天気を表示する市区町村（または座標）。タイムゾーンは日本なら `Asia/Tokyo`。仮地点は東京駅。
2. 日次時刻の希望。指定がなければ06:00ローカル時刻を使う。
