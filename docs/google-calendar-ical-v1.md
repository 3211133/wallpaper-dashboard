# Googleカレンダー連携（iCal取り込み） v1

更新日：2026-12-19 / 状態：実装済み。実際のカレンダーでの確認はまだ

## 目的

Googleカレンダーに入れた予定を壁紙の日付欄に出す。OAuthやAPIキーは使わず、Googleカレンダーの「iCal形式の非公開URL」を、1時間ごとのデータ更新（`refresh-data`）で読む。Cargoの依存は増やさない。

## 設定

1. Googleカレンダーをブラウザで開き、「設定」→ 左の一覧で対象のカレンダー →「カレンダーの統合」→「iCal形式の非公開URL」をコピーする。
2. `data-sources.ini` に1行足す。カレンダーが複数あるときは行を繰り返す。

```ini
calendar_ics_url=https://calendar.google.com/calendar/ical/.../private-.../basic.ics
```

このURLを知っていれば、誰でもパスワードなしで予定を読めてしまう。`data-sources.ini` はGitの管理外にしてあり、ログにもURLを書かない。漏れたときは、Googleカレンダーの同じ画面で「リセット」すると新しいURLに変わる。

## 動き

- `refresh-data` が天気・ニュースと一緒に各URLを `curl.exe` で取得する（1件16 MiBまで）。
- 画面にある21日分（今週の日曜から3週間）の予定を作り、その範囲の `events` を**カレンダーの内容で置き換える**。Googleで消した予定は壁紙からも消える。JSONに手で書いた予定は、カレンダーを設定すると上書きされる。
- どれか1つでも取得や解析に失敗したら、前回の予定をそのまま残し、`calendar.fetch.failed` をログに書く。天気・ニュースの更新は続ける。
- 表示の形：時刻のある予定は `HH:MM 件名`、終日の予定は件名だけ。日をまたぐ予定は、2日目以降は件名だけを出す。1日の中では終日の予定が先で、そのあと時刻順に並べる。1日5件、1件180文字まで（JSON v2の上限）。複数のカレンダーにある同じ行は1つにまとめる。
- 件名のない予定は「(無題)」、キャンセルされた予定（`STATUS:CANCELLED`）は出さない。

## 対応するiCalの範囲

- `VEVENT` の `DTSTART`・`DTEND`・`DURATION`・`SUMMARY`・`UID`・`STATUS`
- 繰り返し `RRULE`：`FREQ=DAILY/WEEKLY/MONTHLY/YEARLY` と `INTERVAL`・`COUNT`・`UNTIL`・`BYDAY`（「第2月曜」「最終金曜」を含む）・`BYMONTHDAY`・`BYMONTH`・`WKST`
- 繰り返しの除外 `EXDATE` と、1回だけ変えた予定（`RECURRENCE-ID`）
- 時刻：UTC（`Z`）、`TZID` 付き、タイムゾーンなし。`TZID` が設定の `timezone` と同じならそのままの時刻、違えばフィードの `VTIMEZONE`（毎年の夏時間の切り替えを含む）で換算する

上記以外を使う繰り返し予定（`BYSETPOS`、`BYWEEKNO` など）は、間違った日に出さないよう表示しない。数は `calendar.rules.skipped` に記録する。`RDATE` は読まない。

## 制限

- 表示はPCの今の時差で計算する。日本のように夏時間のない地域では問題ない。夏時間のある地域では、切り替えの前後で1時間ずれることがある。
- 取り込みは1時間ごとなので、Googleで直した予定が壁紙に出るまで最大1時間（Google側のiCal更新の遅れが加わることもある）。
- 予定の件名はJSON（`data/`、Git管理外）に保存されるが、ログには書かない。

## 実装

- `src/data/ical.rs`：iCalの解析、繰り返しの展開、日ごとの行づくり。単体テストあり。
- `src/data/refresh/`：設定 `calendar_ics_url` の読み込み（`settings.rs`）、取得（`mod.rs`・`fetch.rs`）、JSONへの反映（`output.rs`）。
- `src/clock.rs`：`local_utc_offset_minutes()`（PCの時差）。
