# レイアウトソース v1

更新日：2026-12-16 / 状態：実装済み

## 目的と責務

画面の配置・配色・文字サイズを、フロントエンドの基礎知識がある人が読んで編集できるXML形式で記述する。HTMLやCSSを実行する仕組みではなく、Rustが解釈できる小さな宣言形式である。

```text
layouts/calendar-dashboard.xml
            │ compile-layout（編集後に一度実行）
            ▼
layouts/calendar-dashboard.ir
            │ render / update（毎回読む）
   Compiled Layout + JSON v2 + 現在時刻
            ▼
       wallpaper.bmp
            │ updateだけがWindows APIへ適用・読み戻し確認
```

XMLはレイアウトの唯一の編集元とする。`.ir` はRustが検証して出力する、版付きのプレーンテキスト中間表現である。`.ir` を直接編集せず、XML変更後に `compile-layout` を実行する。生成IRもリポジトリに含め、既存の定期タスクが同じファイルを使えるようにする。

デザイナーが決めるのは画面領域、色、見出しサイズなど。Rustは日付計算、JSONデータの意味、各領域への内容配置、文字の切り詰め、フォント描画、BMP書き出しを担当する。データ提供元はJSON契約の手前に置き、レイアウトや描画処理から分離する。

## 対応するXMLの範囲

- ルートは `<wallpaper version="1">` とし、`header`、`clock`、`calendar`、`news` を各1つだけ含める。
- 子要素は属性だけを持つ空要素（`<header ... />`）とする。タグの入れ子、任意HTML、CSS、JavaScript、外部ファイル参照は扱わない。
- 属性値は二重引用符で囲む。XMLコメントは使える。属性文字列では `&amp;`、`&lt;`、`&gt;`、`&quot;`、`&apos;` を使える。
- 未知のタグ、未知属性、重複属性、重複領域、不正な値は拒否する。エラーにはファイル名と行・列を出す。
- 入力ファイルは256 KiB以下。DTD、外部エンティティ、処理命令、テキストノードは受け付けない。

座標と文字サイズは画面全体に対する百分率で指定する。小数点以下2桁までを受け付け、例の `2.50%` は各出力解像度の幅または高さの2.5%へ換算する。各領域は画面内に収め、領域どうしの重なりを許さない。

## 要素と属性

ルートの必須属性：

| 属性 | 内容 |
|---|---|
| `version` | `1` 固定 |
| `background` | 全体背景色 `#RRGGBB` |
| `panel` | 領域の面色 |
| `accent` | 強調色 |
| `text` | 主文字色 |
| `muted` | 補助文字色 |

子要素はすべて `x`、`y`、`width`、`height` を必須とする。

| 要素 | 追加属性 | 表示上の責任 |
|---|---|---|
| `header` | `title-size`、`subtitle-size` | `dashboard.ini` のタイトルとサブタイトルを配置する |
| `clock` | `date-size`、`time-size` | Rustが現在の年月日と時刻を生成して表示する |
| `calendar` | `current-week-share`、`future-week-share`、`week-title-size-current`、`week-title-size-future`、`date-size-current`、`date-size-future`、`detail-size-current`、`detail-size-future` | 月曜始まりの3週を表示する。今週の高さと来週/再来週の高さを個別に指定し、未来週をカレンダー下端に左右で並べる。`future-week-share`を省略した場合は残りの高さを使う。各週の見出し・日付・詳細の文字サイズも指定する |
| `news` | `title`、`font-size`、`max-items` | JSON v2ニュース領域。`max-items` は1〜3 |

百分率は0〜100、小数点以下2桁まで。配置幅と高さは0%より大きく、各領域の重なりを拒否する。文字サイズは0.25〜10%、`current-week-share` は20〜80%に制限する。`future-week-share` は0%より大きく、今週と未来週の高さの合計は100%以下とする。省略時は未来週の高さを`100% - current-week-share`とする。曜日列、日付・天気・予定の順番、欠損表示、文字の切り詰め規則はコンポーネントの仕様としてRust側で管理する。色はルートの5色を使い、各コンポーネント内の状態色もRust側で決める。

## 初期レイアウト

```xml
<!-- Percentages describe the full output canvas. -->
<wallpaper version="1" background="#111827" panel="#1D2839" accent="#55C2A3" text="#F0F5FA" muted="#9BAABE">
  <header x="2.50%" y="3.00%" width="68.00%" height="15.00%" title-size="2.50%" subtitle-size="1.50%" />
  <clock x="73.50%" y="3.00%" width="24.00%" height="15.00%" date-size="2.00%" time-size="8.50%" />
  <calendar x="2.50%" y="21.00%" width="95.00%" height="61.00%" current-week-share="66.67%" future-week-share="33.33%" week-title-size-current="2.10%" week-title-size-future="1.40%" date-size-current="1.60%" date-size-future="1.10%" detail-size-current="1.40%" detail-size-future="0.90%" />
  <news x="2.50%" y="83.00%" width="95.00%" height="14.00%" title="ニュース" font-size="1.60%" max-items="3" />
</wallpaper>
```

## IRと更新

IRは `format=wallpaper-dashboard-layout`、`version=2` と各色・各領域・各表示値を、決まった順序のUTF-8 `key=value` 行で保存する。値の文字列は改行を許さず、バックスラッシュと等号をエスケープする。未知のキー、欠けた必須キー、非対応バージョンは読み込み時に拒否する。

`compile-layout` は既定XMLを読み、全要素を検証してIRを一時ファイルから確定先へ置き換える。構文・検証に失敗した場合は既存IRを壊さない。`render` と `update` はXMLを実行時に読み直さず、IRを読み込む。`update` の差分署名はIR内容の指紋を含め、レイアウト変更を壁紙へ反映する。

この初版のIRは配置と描画指示を表す。静的背景の画像キャッシュ、画像形式のPNG化、複数モニター別出力はまだ行わない。描画は既存のオフスクリーンBMP経路を維持する。

## データ・適用との境界

JSON v2は `--data` で渡し、各 `render` / `update` で読み直す。現状のアプリはJSONの読み込みと表示モデルへの正規化を行うが、予定・天気・ニュースを外部から集めるデータ生成器は持たない。外部取得元は [ISSUE-003](../issues/issue-003-data-sources.md) の作業として別に設計する。時刻は毎回 `clock.rs` から取得する。

画像生成はBMPまでで、実デスクトップへの適用は既存の `wallpaper.rs` が担当する。`update` はWindowsへ設定した後にパスを読み戻して一致を確かめる。この境界と非表示の定期起動はTASK-010の変更対象外である。
