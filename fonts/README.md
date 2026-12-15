# 同梱フォント

- `DotGothic16-Regular.ttf` — ニュース、祝日名、気温など、ドット数字以外の文字に使う。入手元は Google Fonts（https://github.com/google/fonts/tree/main/ofl/dotgothic16 、2026-12-16取得）。ライセンスは SIL Open Font License 1.1（`OFL.txt`）。

アプリは起動時にこのファイルを自分のプロセス内だけで読み込む（`AddFontResourceExW` の `FR_PRIVATE`）。Windowsへのインストールはしない。ファイルが見つからないときは Yu Gothic UI で描く。作業フォルダー（プロジェクト直下）から相対パスで探すので、定期タスクもプロジェクト直下で動かす。
