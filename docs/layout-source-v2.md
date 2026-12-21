# レイアウトソース v2

更新日：2026-12-16 / 状態：実装済み（v1を置き換え）

## 目的

画面の配置・配色・文字サイズを、入れ子の行と列で書けるXMLとして定義する。v1は4部品の絶対座標（`x/y/width/height`）とカレンダー内部の固定配置しか書けなかった。そのため「上から1:2:1:2」のような比率の指定や、週の並べ替えにもRustの修正が必要だった。v2では次のように改めた。

- `<row>`（左→右）と `<column>`（上→下）を入れ子にして配置する。
- 子要素は `weight` の比で親の空きを分け合う。座標を手で計算しなくてよい。
- 今週・来週・再来週はそれぞれ独立した `<week>` 部品にする。カレンダー内部の配置もXMLで決める。
- 隙間と余白は `gap` と `padding` で書く。描画コードの中には持たない。

```text
layouts/calendar-dashboard.xml          編集する元ファイル
        │ compile-layout（検証して確定）
        ▼
layouts/calendar-dashboard.compiled.xml 正規化したXML（render / update / 定期タスクが読む）
        │ + JSON v2 + 現在時刻 + Bluetooth残量
        ▼
wallpaper.png
```

編集途中のXMLが定期タスクに読まれないよう、確定版（compiled）を分けて残す。確定版は同じXML文法で、省略した既定値もすべて書き出した正規化済みの形にする。直接編集しない。

## スキーマ（XSD）

[layouts/layout-v2.xsd](../layouts/layout-v2.xsd) に、要素・属性・値の形・既定値の説明を置く。レイアウトXMLのルートに次の2属性を書くと、XSDに対応したエディタ（VS CodeのXML拡張、Visual Studio、JetBrains系）が入力中に補完・説明・チェックをする。どちらも描画には影響しない。

```xml
<wallpaper xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
           xsi:noNamespaceSchemaLocation="layout-v2.xsd" version="2" ...>
```

コマンドラインでは `powershell -ExecutionPolicy Bypass -File tools\validate-layout.ps1 [ファイル...]` で同じ検証ができる。XSDで表せない規則（文字サイズの下限0.25%、しきい値の大小関係、子に1ピクセル以上残ることなど）は `compile-layout` が確かめる。属性を足したり変えたりしたときはXSDも直す。XSDと解析器の属性名が食い違うと単体テストが失敗する。

確定する前の確認には、XMLを直接指定してプレビューする。

```powershell
cargo run --release --offline -- render --layout layouts/calendar-dashboard.xml --output target/preview.bmp
```

## 文法

```xml
<wallpaper version="2" background="#070A07" panel="#1E4A2A" accent="#3DFF7A"
           text="#B6F5C4" muted="#5C9468" padding="3.00%" gap="1.50%">
  <row weight="1" gap="1.00%">
    <battery weight="3" font-size="2.50%" />
    <clock date-size="2.00%" time-size="8.50%" />
  </row>
  <week weight="2" offset="0" date-size="1.60%" detail-size="1.40%" />
  <row weight="1" gap="1.00%">
    <week offset="1" date-size="1.10%" detail-size="0.90%" />
    <week offset="2" date-size="1.10%" detail-size="0.90%" />
  </row>
  <news weight="2" title="ニュース" font-size="1.60%" max-items="20" columns="2" />
</wallpaper>
```

この例では上から順に、上段（電池と時計）・今週・来週と再来週・ニュースの高さが 1:2:1:2 になる。

### 配置のルール

- `<wallpaper>` は縦並びの `<column>` として扱う。
- 親は `padding` を四辺から引き、子どうしの間に `gap` を置く。残りの長さを子の `weight` の比で分ける。交差方向（rowなら高さ、columnなら幅）は親いっぱいに広げる。
- 端数は累積で丸め、子の合計が親の空きとちょうど一致するようにする。
- `gap`、`padding`、`*-size` の百分率は、すべて**画面の高さ**に対する割合とする。縦と横で同じ見た目の間隔になる。小数点以下2桁まで書ける。

### 要素

| 要素 | 属性 | 内容 |
|---|---|---|
| `wallpaper` | `version="2"`、`background` `panel` `accent` `text` `muted`（必須の色。`panel` はマスと枠の線、区切り線、ゲージの空き部分の色で、中は `background` で塗る）、`saturday`（既定 `#78AAF5`）、`holiday`（日曜・祝日、既定 `#F07878`）、`warning`（注意の色：負荷の高いPC、減った電池、古いデータ。既定 `#F0B146`）、`critical`（警告の色：負荷の非常に高いPC、ほぼ空の電池。既定 `#E85B5B`）、`font`（文字の書体。既定 `DotGothic16`＝同梱フォント。インストール済みの書体名も書ける）、`inner-padding`（各部品の枠と中身の間。省略時は画面の高さの1%を4〜10pxに収めた値）、`week-start`（週の始まり。`sunday`＝既定、`monday`）、アイコンの色 `icon-sun`（太陽と雷）`icon-cloud` `icon-dark-cloud`（雷雨の雲）`icon-rain` `icon-snow` `icon-fog` `icon-moon`（月の明るい部分）、`padding`、`gap` | ルート。縦並び |
| `row` / `column` | `weight`、`gap`、`padding` | 子要素を横／縦に並べる。子は1つ以上必要 |
| `spacer` | `weight` | 何も描かない空き |
| `system` | `weight`、`font-size`、`warning-at`（既定75）、`critical-at`（既定90）、`items`（出す項目と順番。`cpu` `memory` `disks` `uptime` を空白区切り。既定は4つ全部）、`drives`（出すドライブ文字。例 `"C D"`。既定は固定ドライブ全部）、`cpu-label`（既定「CPU」）、`memory-label`（既定「メモリ」）、`disk-label`（`{drive}` がドライブ文字。既定「{drive}: 空き」）、`uptime-label`（既定「起動から」） | このPCのCPU使用率、メモリ使用率、内蔵ドライブ（C:、D:…）ごとの空き容量、起動からの時間を、ドット数字の値・ゲージ・小さな見出しの3段で左端から並べる。値は5分おきに測り直し（CPUは0.25秒かけて測る）、その間は `data/sensors-cache.txt` に残した前回の値を使う。起動からの時間だけは毎分進める。使用率が `warning-at`% 以上で `warning` 色、`critical-at`% 以上で `critical` 色 |
| `battery` | `weight`、`font-size`、`warning-at`（既定50）、`critical-at`（既定20） | 接続中Bluetooth機器を種類の絵（キーボード、マウス、ヘッドホン、ゲームパッド、その他）と残量で示し、領域の右端から左へ並べる。時計の左に置く想定。残量が `warning-at`% 以下で `warning` 色、`critical-at`% 以下で `critical` 色。機器がなければ何も描かない。種類の決め方は [bluetooth-battery.md](bluetooth-battery.md) |
| `clock` | `weight`、`style`（`thin` または `pixel`、既定 `pixel`）、`date-size`、`time-size`、`date-format`（`{yyyy}` `{yy}` `{M}` `{MM}` `{d}` `{dd}` `{ddd}`＝曜日。既定は `pixel` が `{yyyy}/{MM}/{dd}`、`thin` が `{M}月{d}日`）、`time-format`（`{H}` `{HH}`＝24時間、`{h}` `{hh}`＝12時間、`{mm}`、`{ampm}`＝AM/PM。既定 `{HH}:{mm}`） | 日付と時刻を右寄せで表示する。`thin` は細いなめらかな書体（Segoe UI Light）、`pixel` は5×7ドットの数字。`pixel` で描けるのは数字と `: / . - A P M` と空白だけで、ほかの文字を含む書式はエラーにする |
| `week` | `weight`、`offset`（0=今週, 1=来週, 2=再来週）、`date-size`、`detail-size`、`max-events`、`weather`（`show` / `hide`。既定は今週・来週 `show`、再来週 `hide`）、`weather-size`（天気の気温とアイコンの大きさの元になる文字サイズ。既定は `detail-size` と同じ）、`more-text`（入りきらない予定の数の行。`{n}` が件数。既定「ほか{n}件」） | `week-start` で始まる1週間7日分。週の見出しは付けない。四角い枠のマスの左上に時計と同じドット数字で大きく日を書き、行の先頭と1日だけ前に小さく「12/」を付ける（曜日は書かず、日曜・祝日の赤と土曜の青で示す）。その下に祝日名と予定、右下に天気（最高/最低気温とアイコン、今週と来週のみ）を置く。予定がない日は何も書かない。今日はaccent色の枠で囲み、中を薄くaccent色にする。来週以降のマスは枠を暗くする。日曜・祝日と土曜の日付は `holiday` / `saturday` 色、過ぎた日は薄くする。`max-events` の既定は今週2件、それ以外1件。マスに入りきらないときは最後の1行を「ほか○件」にする |
| `news` | `weight`、`title`、`font-size`、`max-items`（1〜20）、`columns`（1〜4、既定1）、`empty-text`（見出しが無いとき。既定「ニュースなし」）、`stale-text`（データが古いとき見出しに足す文字。既定「データが古い」、空なら足さない） | JSON v2の見出しと天気の出典。見出しは上から下へ詰め、列が埋まったら右の列へ進む。領域に入りきらない分は描かない |
| `sky` | `weight`、`title`、`font-size`、`rain-highlight-at`（既定50）、`rain-label`（既定「降水確率」）、`sunrise-label`（既定「日の出」）、`sunset-label`（既定「日の入り」）、`moon-names`（月齢の呼び名9つをカンマ区切りで新月から順に。既定「新月,三日月,上弦の月,十三夜,満月,十六夜,寝待月,下弦の月,有明月」） | 今日の降水確率（`rain-highlight-at`% 以上は土曜の青）、日の出、日の入り、月（満ち欠けの絵、呼び名、正午の月齢）を4行で示す。降水確率と日の出入りはJSON v2の当日の `sky`、月はその場で計算する（Meeusの新月計算、誤差1時間程度）。データがなければ `--` を出す |

値の範囲：`weight` は1〜1000の整数（既定1）、`gap`・`padding`・`inner-padding` は0〜20%（既定0%）、文字サイズは0.25〜10%、`max-events` は0〜5。`system` のしきい値は1〜100で `warning-at` ≦ `critical-at`、`battery` は0〜100で `critical-at` ≦ `warning-at`、`rain-highlight-at` は0〜101（101で色を変えない）。`font` は1〜31文字。画面に出す文字（`*-label`、`*-text`、月の呼び名）は0〜40文字で、空にするとその文字を出さない。`{…}` に書ける名前は属性ごとに決まっていて、それ以外はエラーにする。

同じ部品を複数置いてもよく、置かない部品は描画しない。

### 拒否するもの

未知の要素と属性（ルートの `xmlns:xsi` と `xsi:noNamespaceSchemaLocation` は除く）、重複した属性、閉じタグの不一致、部品要素の中の子要素、空の `row`/`column`、テキストノード、DTD、処理命令、属性の単引用符は受け付けない。入れ子は8段まで、要素数は64個まで、ファイルは256 KiB以下とする。エラーにはファイル名と行・列を付ける。

`padding` や `gap` が大きすぎて子に1ピクセルも残らない場合は、`wallpaper > row[1] > week[2]` のように要素の位置を示して失敗する。`compile-layout` はこの確認を1920×1080で行う。`render` と `update` は実際の出力サイズで行う。

`version="1"` のファイルは、v2への書き換えを案内するエラーにする。

## v1からの移行

| v1 | v2 |
|---|---|
| `header`（実際には電池残量だけを表示していた。`subtitle-size` は未使用） | `battery font-size` |
| `calendar` の `current-week-share` / `future-week-share` | `week` 要素3つと、それを囲む `row`/`column` の `weight` |
| `calendar` の `*-current` / `*-future` 文字サイズ | 各 `week` の `date-size` / `detail-size`（見出しは廃止） |
| 各要素の `x/y/width/height` | `weight`、`gap`、`padding` |
| `layouts/calendar-dashboard.ir`（key=value形式） | `layouts/calendar-dashboard.compiled.xml` |

## 境界

日付計算、各部品の中の文字配置と切り詰め、状態色、フォント描画、画像（PNG）書き出しはRust側の責務とする。データの取得と適用の境界は v1 と変わらない（[data-provider-v1.md](archive/data-provider-v1.md)、[rendering-pipeline.md](rendering-pipeline.md)）。
