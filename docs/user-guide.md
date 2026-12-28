# Wallpaper Dashboard の使い方

カレンダー、時計、PCの状態、天気、ニュースを描いた画像を、Windowsの壁紙として毎分更新します。

## 入っているもの

- `wallpaper-dashboard.exe` — 本体
- `hidden-launcher.exe` — 定期タスクが画面を出さずに本体を動かすためのもの
- `layouts/` — 画面のレイアウト（`calendar-dashboard.xml` を編集します）
- `examples/` — 設定ファイルのひな形
- `fonts/` — 同梱フォント（DotGothic16、SIL Open Font License 1.1）

## はじめに

置きっぱなしにできるフォルダーへ展開します。設定・取得したデータ・ログもこのフォルダーにできます。定期タスクはこのフォルダーを指すので、登録後は移動しないでください。そのフォルダーでPowerShellを開いて次を実行します。

```powershell
.\wallpaper-dashboard.exe init
```

```powershell
Copy-Item examples\data-sources.ini.example data-sources.ini
```

`data-sources.ini` に緯度・経度を書きます。Googleカレンダーの予定を出すときは、`calendar_ics_url=` にiCal形式の非公開URLを足します（Googleカレンダーの「設定」→ カレンダー →「iCal形式の非公開URL」）。このURLはパスワードなしで予定が読めるので、ファイルを人に渡さないでください。

データを取り、2つの定期タスクを登録します。

```powershell
.\wallpaper-dashboard.exe refresh-data
```

```powershell
.\wallpaper-dashboard.exe install-data-schedule --at 02:00 --interval-hours 1
```

```powershell
.\wallpaper-dashboard.exe install-schedule --data data/calendar-dashboard-data-v2.json --interval-minutes 1
```

これで壁紙は毎分、天気・ニュース・予定は毎時更新されます。スリープ中に逃した分は復帰後に補います。

## 天気やニュースが要らないとき

`data-sources.ini` に書くと、そこには接続しません。

```ini
weather=off
news=off
```

`weather=off` なら緯度・経度は要りません。両方オフにしてカレンダーのURLも書かなければ、一切通信しません。空になった欄は、下の「見た目を変える」で `<news>` と `<sky>` を消すと無くなり、そのぶんカレンダーが広がります。

レイアウトに出ていないものも取りに行きません。`<news>` を消せばニュースは取らず、天気は `<days>`（`<week>`）か `<sky>` があるとき、予定は `<days>` があるときだけ取ります。PCの中も同じで、`<system>` の `items` に無い値や `drives` に無いドライブは測らず、`<battery>` が無ければ Bluetooth 機器に問い合わせません。

どれかの取得に失敗しても、ほかは更新されます。失敗したものは前の内容のまま残り、長く続くとニュース欄に「データが古い」と出ます。

同じファイルで、気温を華氏にしたり（`temperature_unit=fahrenheit`）、「データが古い」と出すまでの時間を変えたり（`stale_after_hours=36`）できます。

## 見た目を変える

`layouts/calendar-dashboard.xml` を編集します。書き方はファイル冒頭のコメントに、使える属性と既定値はすべて `layouts/layout-v2.xsd` にあります（XSDに対応したエディターなら補完も効きます）。変えられるのは、たとえば次のものです。

- 欄の並び、大きさの比率、余白、色（天気のアイコンと月の色も）
- 各欄の中身：時計、PCの状態、電池、カレンダーのマス、ニュース、今日の空の、それぞれ何をどこにどの大きさ・書体・色で出すか
- 画面の文字：見出し、「CPU」「降水確率」「ニュースなし」「ほか○件」、月の呼び名など
- PCの状態に出す項目と順番（`items`）、出すドライブ（`drives`）、色が変わる使用率（`warning-at` `critical-at`）
- 週の始まり（`week-start="monday"`）、曜日ごとのマスの幅

各欄は中に要素を並べて組み立てます。使える要素は、枠（`<box>`）、横・縦の並び（`<row>` `<column>`）、文字（`<text>`、`font` で書体も）、ドット文字（`<digits>`）、アイコン（`<icon>`）、ゲージ（`<bar>`）、区切り線（`<line>`）、月（`<moon>`）、予定（`<events>`）、ニュースの見出し（`<headlines>`）、空き（`<spacer>`）です。`{HH}:{mm}` や `{value}` のように書いたところに、その欄の値が入ります。たとえば時計を12時間表示の細い書体にするには、次のように書きます。

```xml
<clock weight="1">
  <box padding="inner">
    <text value="{M}月{d}日({ddd})" size="2.60%" color="muted" align="end" font="Yu Gothic UI" font-weight="300" />
    <text value="{ampm} {h}:{mm}" size="9.50%" align="end" font="Segoe UI Light" font-weight="300" />
  </box>
</clock>
```

PCの状態は項目ごとに、電池は機器ごとに、カレンダーは日ごとに、中の要素を1つずつ描きます。土日のマスを平日の半分の幅にするには、`week-start="monday"` にして次のように書きます。

```xml
<days weight="259" week="0" weights="2 2 2 2 2 1 1">
  <use name="large-day" />
</days>
```

`<define name="...">` で名前を付けた要素は、`<use name="..."/>` で何度でも使えます。どの欄で何の値と条件が使えるかは、ファイル冒頭のコメントと `layout-v2.xsd` にあります。

中身を書かずに `<clock date-size="2.40%" time-size="8.50%" />` のように属性だけで書いた欄も、そのまま使えます。

確かめるには、画像だけを作って開きます。

```powershell
.\wallpaper-dashboard.exe render --layout layouts/calendar-dashboard.xml --output preview.png
```

よければ確定します。確定するまで壁紙には反映されません。

```powershell
.\wallpaper-dashboard.exe compile-layout
```

画像の大きさは `dashboard.ini` にあります。壁紙はモニターごとにその解像度で描かれます。

## 祝日と休みの日

`dashboard.ini` で決めます。日本の祝日は赤く出ます。

```ini
# 日本の祝日を出さない
holidays=none
# 自分の休みを祝日と同じ赤で出す（何行でも。名前は省けます）
holiday=2026-12-29 年末休み
```

## 新しい版に更新する

使っているフォルダーのまま、プログラムと同梱ファイルだけを入れ替えます。設定（`dashboard.ini`、`data-sources.ini` など）、取得したデータ、編集したレイアウトはそのまま残ります。新しいzipを別のフォルダーに展開して使い始めると、定期タスクは古い版を動かし続けるので、そうしないでください。

以下は、使っているフォルダーでPowerShellを開いて実行します。

1. 新しい版のzipを、使っているフォルダーとは別の場所（ダウンロードフォルダーなど）に展開します。展開したフォルダーの場所を `$new` に入れておきます。

   ```powershell
   $new = "$env:USERPROFILE\Downloads\wallpaper-dashboard-<版>-windows-x64"
   ```

2. 定期タスクを止めます。

   ```powershell
   .\wallpaper-dashboard.exe remove-schedule
   ```

   ```powershell
   .\wallpaper-dashboard.exe remove-data-schedule
   ```

3. 今のフォルダーを丸ごと控えます。カレンダーの非公開URLも入るので、控えは人に渡さないでください。

   ```powershell
   Copy-Item -Recurse . ..\wallpaper-dashboard-backup
   ```

4. プログラムと同梱ファイルを入れ替えます。`layouts` の中は、書き方の定義（`layout-v2.xsd`）だけを入れ替えます。

   ```powershell
   Copy-Item "$new\*.exe", "$new\README.md", "$new\LICENSE" .
   ```

   ```powershell
   Copy-Item "$new\fonts\*" fonts -Force
   ```

   ```powershell
   Copy-Item "$new\examples\*" examples -Force
   ```

   ```powershell
   Copy-Item "$new\layouts\layout-v2.xsd" layouts -Force
   ```

   レイアウトを編集していなければ、新しい版の既定のレイアウトに入れ替えても構いません。

   ```powershell
   Copy-Item "$new\layouts\calendar-dashboard.xml" layouts -Force
   ```

5. **0.3.0 以前から更新するときだけ**：0.3.0 までは、設定とデータが `%LOCALAPPDATA%\WallpaperDashboard` にできていることがありました。次で確かめます。

   ```powershell
   .\wallpaper-dashboard.exe show-paths
   ```

   1行目が `data folder: C:\Users\<名前>\AppData\Local\WallpaperDashboard` なら、そこにある設定とデータをこのフォルダーへコピーし、古いフォルダーは名前を変えて残します。うまく動いたのを確かめてから消してください。

   ```powershell
   $old = "$env:LOCALAPPDATA\WallpaperDashboard"
   ```

   ```powershell
   Copy-Item "$old\*.ini" . -Force
   ```

   ```powershell
   Copy-Item -Recurse "$old\data" .
   ```

   ```powershell
   Rename-Item $old WallpaperDashboard.old
   ```

   もう一度 `show-paths` を実行し、1行目がこのフォルダーになったことを確かめます。0.2.0 のzipにあった `docs` と `tools` のフォルダーは使わないので、消して構いません。

6. レイアウトを確定し直し、画像を確かめます。

   ```powershell
   .\wallpaper-dashboard.exe compile-layout
   ```

   ```powershell
   .\wallpaper-dashboard.exe render --data data/calendar-dashboard-data-v2.json --output preview.png
   ```

   `preview.png` を開き、編集した見た目が残っていることを確かめます。`--version` で新しい版になったことも確かめられます。

7. 定期タスクを登録し直します。間隔や時刻を変えていた場合は、その値にします。

   ```powershell
   .\wallpaper-dashboard.exe install-data-schedule --at 02:00 --interval-hours 1
   ```

   ```powershell
   .\wallpaper-dashboard.exe install-schedule --data data/calendar-dashboard-data-v2.json --interval-minutes 1
   ```

   1分ほど待ち、壁紙が変わることと、`logs/wallpaper-dashboard.jsonl` の最後に `exit_code=0` が出ることを確かめます。

うまく動かないときは、2つのタスクを解除し（手順2）、このフォルダーを消して `..\wallpaper-dashboard-backup` を元の名前に戻します。手順5で設定を移していたら、`WallpaperDashboard.old` も元の名前に戻します。そのうえで古い版のフォルダーで手順7を実行すると、更新前に戻ります。

## 止める・やめる

```powershell
.\wallpaper-dashboard.exe remove-schedule
```

```powershell
.\wallpaper-dashboard.exe remove-data-schedule
```

2つのタスクを解除したら、フォルダーごと削除して構いません。壁紙は最後の画像のまま残るので、Windowsの設定から戻してください。

## うまく動かないとき

実行の記録は `logs/wallpaper-dashboard.jsonl` にあります。今の状態は次で確かめられます。

```powershell
.\wallpaper-dashboard.exe schedule-status
```

```powershell
.\wallpaper-dashboard.exe show-paths
```

コマンドの一覧は `.\wallpaper-dashboard.exe --help` で出ます。

`cache/` フォルダーには、背景や枠など毎回変わらない部分を画面の大きさごとに描いた画像（`static-1920x1080.rgb` など）と、前回描いた文字やアイコン（`text-1920x1080.bin` など）を置いています。レイアウトやフォントを変えたときは自動で描き直すので、普段は触らなくて構いません。消しても次の更新で作り直されます。

## ダウンロードしたzipを確かめる

署名していない実行ファイルのため、初回にSmartScreenの警告が出ることがあります。代わりに、zipがこのリポジトリのGitHub Actionsでビルドされたことを確かめられます。

```powershell
gh attestation verify wallpaper-dashboard-<版>-windows-x64.zip --repo 3211133/wallpaper-dashboard
```

```powershell
(Get-FileHash wallpaper-dashboard-<版>-windows-x64.zip -Algorithm SHA256).Hash
```

1つ目は [GitHub CLI](https://cli.github.com/) が要ります。2つ目の値が、リリースに添付した `SHA256SUMS.txt` と同じならzipは公開時から変わっていません。

ソースと開発者向けの資料: https://github.com/3211133/wallpaper-dashboard
