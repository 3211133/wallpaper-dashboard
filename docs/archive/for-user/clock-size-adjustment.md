# 時計サイズの調整（2026-12-15）

レイアウトXMLの時刻表示を4.50%から6.00%へ拡大した後、時計表示をさらに広げてほしいという希望に合わせ、日付を2.00%、時刻を8.50%にしました。前の6.00%版に比べ、文字の占有面積はおよそ2倍です。時計の配置枠や他の領域はそのままです。

変更元は [calendar-dashboard.xml](../../../layouts/calendar-dashboard.xml)、生成された中間表現は [calendar-dashboard.ir](../layouts/calendar-dashboard.ir) です。最新のプレビューは [clock-double-area-preview.bmp](../target/clock-double-area-preview.bmp)。

既存の対話ユーザー用壁紙タスクから反映し、Task Schedulerの最終結果0と `wallpaper.apply.completed` の読み戻しパス一致を確認しました。
