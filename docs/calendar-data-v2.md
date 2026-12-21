# Dashboard JSON入力仕様 v2（カレンダー）

更新日：2026-12-15 / 状態：初回実装済み。入力源はローカルJSON

## 目的

日付単位の天気・予定とニュース見出しを、v1の汎用項目と混ぜずに表す。v1入力との互換性を保つため、`schema_version` を2にした別形式とする。外部API、認証情報、取得処理はこの契約に含めない。

## ルート

```json
{
  "schema_version": 2,
  "generated_at": "2026-12-15T00:20:00+09:00",
  "stale_after_seconds": 3600,
  "days": [
    {
      "date": "2026-12-15",
      "weather": "晴れ 9° / 2°",
      "events": ["09:30 定例ミーティング"]
    }
  ],
  "news": ["ニュース見出しのサンプル"]
}
```

JSONはUTF-8で最大1 MiB。`generated_at` はタイムゾーン付きRFC 3339日時。

## フィールド

| フィールド | 型 | ルール |
|---|---|---|
| `schema_version` | integer | 必須。`2` のみ受け付ける。 |
| `generated_at` | string | 必須。共通入力契約と同じRFC 3339検証を行う。 |
| `stale_after_seconds` | integer | 任意。省略時は3600秒。0〜31,536,000。0で全体の古さ判定を無効化する。 |
| `days` | array | 必須。0〜27件。`refresh-data` は、週が日曜始まりでも月曜始まりでも画面の3週間がそろう範囲（22日、日曜は27日）を書く。 |
| `days[].date` | string | 必須。実在する日付の `YYYY-MM-DD`。1〜9999年。重複不可。 |
| `days[].weather` | string または null | 必須。文字列は最大120文字。単位や記法は表示元に任せる。 |
| `days[].events` | string array | 必須。0〜5件、各最大180文字。 |
| `days[].sky` | object または null | 任意。`{"rain": 0〜100 または null, "sunrise": "HH:MM", "sunset": "HH:MM"}`。降水確率（その日の最大）と日の出・日の入り。`refresh-data` がOpen-Meteoから今週・来週分を入れ、過ぎた日は前の値を残す。`sky` 部品が当日の値を使う。 |
| `news` | string array | 必須。0〜20件、各最大220文字。見出し本文だけを持つ。 |
| `weather_attribution` | string または null | 任意。最大120文字。値があればニュース領域の下端へ帰属表示する。 |

定義外フィールドは拒否する。配列の順序は入力順に意味を持たず、日付で画面位置を決める。画面範囲外の日付も入力として受け付けるが描画されない。表示範囲にデータが無い日やnull値は、レイアウト契約のプレースホルダーを出す。制御文字や改行は表示時に空白へ置換し、幅を超えた文字列は切り詰める。

`generated_at` からの経過が `stale_after_seconds` を超えたら、値は残したまま全体を古いデータとして注意表示する。将来、天気やニュースごとに別々の取得時刻が必要になった場合は契約を拡張する。

## 互換性

- `schema_version: 1` は従来どおり `items` を読む。
- `schema_version: 2` は `days` と `news` を読む。
- v1とv2の画面モデルは分岐し、v1の既存出力と署名は維持する。
- v2では日付、天気、全予定、ニュース見出し、全体のSTALE状態を可視値署名に含め、時計の分変更も引き続き署名へ含める。

## サンプル

[calendar-dashboard-data-v2.json](../examples/calendar-dashboard-data-v2.json) は2026年12月から2027年1月へ移る21日間のローカル例で、外部サービスには接続しない。
