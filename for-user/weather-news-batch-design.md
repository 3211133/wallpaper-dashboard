# 天気・ニュース日次バッチ（2026-12-15 完了）

日次バッチで天気・日本語ニュースを取得し、JSON v2を作る機能を実装しました。壁紙更新は既存どおり毎分実行し、最新JSONを読むだけです。ニュースはNHKニュースRSS、天気はOpen-Meteoを使います。ニュース取得にAPIキーは不要です。

NHKニュースの公開RSSから見出しだけを最大3件取得し、本文・画像・リンクは保存しません。個人PCの壁紙表示を範囲とし、将来アプリを配布・公開する場合は利用条件と見出しの権利を再確認します。Open-Meteoはキー不要で16日予報を提供し、CC BY 4.0に基づく表示クレジットを壁紙へ表示します。

NHK RSSのfixture parserと既存機能を含む25件の単体テストが成功しました。東京駅を仮地点にして16日分の天気とニュース見出し3件を取得し、JSON v2を生成しました。毎朝06:00の隠しデータ更新タスクを登録して手動起動し、Task Schedulerの最終結果0を確認しました。壁紙更新タスクも生成JSONを読む1分周期へ更新され、Windowsが現在の壁紙パスを `wallpaper.bmp` として読み戻す成功ログを確認しました。天気地点は [data-sources.ini](../data-sources.ini) を後で実地点へ変更できます。設計と出典は [weather-news-refresh-v1.md](../docs/weather-news-refresh-v1.md)、作業は [TASK-012](../tasks/task-012-weather-news-daily-batch.md) に記録しています。
