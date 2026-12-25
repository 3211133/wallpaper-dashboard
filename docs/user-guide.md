# Wallpaper Dashboard の使い方

カレンダー、時計、PCの状態、天気、ニュースを描いた画像を、Windowsの壁紙として毎分更新します。

## 入っているもの

- `wallpaper-dashboard.exe` — 本体
- `hidden-launcher.exe` — 定期タスクが画面を出さずに本体を動かすためのもの
- `layouts/` — 画面のレイアウト（`calendar-dashboard.xml` を編集します）
- `examples/` — 設定ファイルのひな形
- `fonts/` — 同梱フォント（DotGothic16、SIL Open Font License 1.1）

## はじめに

置きっぱなしにできるフォルダーへ展開します。定期タスクはこのフォルダーを指すので、登録後は移動しないでください。そのフォルダーでPowerShellを開いて次を実行します。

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

## 既存環境を新版へ更新する

設定やレイアウトを残したまま、現在のフォルダーで実行ファイルを更新します。新しいZIPを別の場所に展開するだけでは、登録済みのタスクが旧版を実行し続けます。

1. 旧版の実行フォルダーで次を実行し、バージョン、データフォルダー、定期タスクの設定（周期、引数、作業フォルダー）を控えます。独自の設定をしている場合は、再登録時にも同じ値を使います。

   ~~~powershell
   .\wallpaper-dashboard.exe --version
   .\wallpaper-dashboard.exe show-paths
   .\wallpaper-dashboard.exe schedule-status
   .\wallpaper-dashboard.exe data-schedule-status
   ~~~

2. 次の2つで定期実行を解除します。実行中のタスクが終了したことを確認してから、実行フォルダーとデータフォルダーを別の安全な場所へバックアップします。非公開カレンダーURLも含まれるため、バックアップを共有しないでください。

   ~~~powershell
   .\wallpaper-dashboard.exe remove-schedule
   .\wallpaper-dashboard.exe remove-data-schedule
   ~~~

3. Releasesから新版のZIPを取得し、別の一時フォルダーに展開します。必要に応じて後述の方法でチェックサムを確認してください。現在の実行フォルダーへ2つのexe、同梱フォント、examples、README、LICENSE、対応するXSDをコピーします。ZIP全体を無条件に上書きしないでください。ini、data、logs、編集済みのXML、確定版XMLは保持します。データフォルダーに同梱リソースのコピーがある場合はそちらが優先されるので、必要なリソースの更新先も確認します。

4. 新版のリリースノートにレイアウト移行の指示があれば従います。既定レイアウトに戻したい場合のみ、新版の同梱XMLを採用します。ユーザーのXMLを保持した場合は新版でプレビューし、問題がなければ再コンパイルします。以下は既定のパスを使う場合の例です。データフォルダーが別の場合は、実際のXMLパスを指定してプレビューしてください。

   ~~~powershell
   .\wallpaper-dashboard.exe --version
   .\wallpaper-dashboard.exe render --layout layouts/calendar-dashboard.xml --output preview.png
   .\wallpaper-dashboard.exe compile-layout
   ~~~

5. 以前有効だったタスクを、控えた設定で再登録します。下記は初期設定と同じ場合の例です。

   ~~~powershell
   .\wallpaper-dashboard.exe refresh-data
   .\wallpaper-dashboard.exe install-data-schedule --at 02:00 --interval-hours 1
   .\wallpaper-dashboard.exe install-schedule --data data/calendar-dashboard-data-v2.json --interval-minutes 1
   .\wallpaper-dashboard.exe schedule-status
   .\wallpaper-dashboard.exe data-schedule-status
   ~~~

6. 自然周期で壁紙が更新されることと、ログに失敗がないことを確認します。

失敗した場合は新版のタスクを解除し、バックアップした旧版の実行ファイル・リソース・設定・データを元の場所へ戻して、旧版のタスクを控えた設定で再登録してください。正常動作を確認するまでバックアップを残してください。

## 天気やニュースが要らないとき

`data-sources.ini` に書くと、そこには接続しません。

```ini
weather=off
news=off
```

`weather=off` なら緯度・経度は要りません。両方オフにしてカレンダーのURLも書かなければ、一切通信しません。空になった欄は、下の「見た目を変える」で `<news>` と `<sky>` を消すと無くなり、そのぶんカレンダーが広がります。

どれかの取得に失敗しても、ほかは更新されます。失敗したものは前の内容のまま残り、長く続くとニュース欄に「データが古い」と出ます。

同じファイルで、気温を華氏にしたり（`temperature_unit=fahrenheit`）、「データが古い」と出すまでの時間を変えたり（`stale_after_hours=36`）できます。

## 見た目を変える

`layouts/calendar-dashboard.xml` を編集します。書き方はファイル冒頭のコメントに、使える属性と既定値はすべて `layouts/layout-v2.xsd` にあります（XSDに対応したエディターなら補完も効きます）。変えられるのは、たとえば次のものです。

- 欄の並び、大きさの比率、余白、文字の大きさと書体、色（天気のアイコンと月の色も）
- 画面の文字：見出し、「CPU」「降水確率」「ニュースなし」「ほか○件」、月の呼び名など
- PCの状態に出す項目と順番（`items`）、出すドライブ（`drives`）
- 週の始まり（`week-start="monday"`）
- 時計と日付の書式（`time-format="{h}:{mm} {ampm}"` で12時間表示など）
- ニュースの件数と列数、1日に出す予定の数、天気を出す週

```xml
<system weight="2" font-size="2.00%" items="cpu memory disks" drives="C" />
```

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
