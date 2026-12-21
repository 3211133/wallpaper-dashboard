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

## 見た目を変える

`layouts/calendar-dashboard.xml` を編集します。並び、大きさの比率、色、文字の大きさ、見出し、ニュースの件数などを変えられます。書き方はファイル冒頭のコメントにあります。

確かめるには、画像だけを作って開きます。

```powershell
.\wallpaper-dashboard.exe render --layout layouts/calendar-dashboard.xml --output preview.png
```

よければ確定します。確定するまで壁紙には反映されません。

```powershell
.\wallpaper-dashboard.exe compile-layout
```

画像の大きさは `dashboard.ini` にあります。壁紙はモニターごとにその解像度で描かれます。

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
