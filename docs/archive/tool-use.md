# ToolUse計画とレビュー

更新日：2026-12-14

## 用語

ここでのToolUseは、作業者が呼び出すツール操作を指す。シェルへ入力するPowerShell/Cargoコマンド、アプリのCLIコマンドとは別に計画・記録する。たとえば、UI自動化、画像確認、ファイル編集用ツールの利用が該当する。

## 実行前に記録する項目

| 項目 | 記載内容 |
|---|---|
| ToolUse ID・ツール名 | 例：Computer Use (`@oai/sky`)、`view_image`、`apply_patch` |
| 対象 | アプリ、ウィンドウ、ファイル |
| 操作 | 読み取り／編集／UI状態変更など |
| 予想 | 操作後に確認できる状態、または予想される失敗 |
| 回復・停止条件 | 失敗時の再観察方法、止める条件、残る状態 |

## 実行後レビュー

実績を同じ表へ記入する。ToolUseが意図した対象でなく別ウィンドウに届いた場合、現在状態を再取得し、定めた回復手順を一度実施してなお失敗したら停止する。モーダルや作業中の画面を開いたままにした場合は、そのことを必ず利用者へ知らせる。

ツール利用を事後に記録する場合も `UNPLANNED` と明記し、事前に予想・回復手順を用意しなかった理由と、次回の予防策を書く。

実際のToolUseと結果は [implementation-command-log.md](implementation-command-log.md) の事後レビューに記録する。

## 現在の作業計画

| ID | ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|---|
| WU-015 | `apply_patch` で自動化ゴールと作業管理を更新 | TASK-001ではPowerShell起動を診断手段と明記し、ISSUE-002の定期実行を実装対象へ引き上げる | 手動確認と無人自動更新の完了条件が分離され、既存トリガー要件がtasksに載る | 完了。TASK-005を実装段階へ進め、ISSUE-002にログオン時＋毎分の初期案とスリープ復帰要件を反映。現在の権限ブロッカーは別途保持。 |
| WU-016 | `apply_patch` でTask Scheduler自動登録とCLIを実装 | `src/scheduler.rs`を追加し、`install-schedule`、`schedule-status`、`remove-schedule`をCLIへ接続。README・コマンド説明・設計・作業管理も実装と一致させる | 依存追加なしで、ログオンユーザーの対話トークン、間隔指定、重複起動抑止、スリープ復帰後の実行を登録できる | XMLのパス・引用符・トリガー設定を読み返す。ビルド後にタスク登録がアクセス拒否となった場合、壁紙が変わったと報告せず権限境界を記録する。 |
| WU-017 | `clock__curr_time` と `clock.sleep` | 登録済み周期タスクの次回時刻を越えるまで待ち、初回の自動実行を確認する | Task Schedulerの最終結果が0になり、ログに`wallpaper.update.skipped`または`wallpaper.apply.completed`と`command.completed`が追記される | 完了。最初の境界では発火せず手動`schtasks /Run`で対話トークン経路を切り分けた。WU-018の境界修正後に周期起動を確認。 |
| WU-018 | `apply_patch` で周期タスクの初回時刻計算を修正 | 最初の実行境界を登録処理の現在時刻より指定間隔だけ未来に置き、既存タスクを更新する | 次回実行時刻が未来の境界になり、1分後のTask Scheduler起動がログと最終結果に現れる | 完了。登録時刻+1分を開始境界にして、13:13:01Zと13:14:02Zの自動実行を確認。両方`wallpaper.update.skipped`、`command.completed`、Last Result 0。 |
| WU-019 | `apply_patch` で定期実行中の黒いコンソール表示をIssue化 | `issues/issue-010-scheduled-console-window.md` と `issues/README.md` に症状、受入条件、候補調査、実機確認条件を追加する | タスクの無人実行中はコンソールを表示せず、手動CLIの標準出力は維持する課題が追跡できる | 完了。最初の追記パッチは実行計画の既存行と一致せず失敗したため、実ファイルを読み直してから適用。C-157で本文・一覧リンク・状態を確認。タスク設定は変更なし。 |
| WU-020 | `apply_patch` で完了済み確認と残作業を管理資料へ反映 | TASK-001をDoneにし、TASK-005とISSUE-002に周期起動の実測・スリープ復帰の未確認を記録。for-userの古い手動依頼とコマンド資料も現状に合わせ、実行記録を中央ログへ集約する | 確認済み事項と未確認事項が分かれ、古い手動実行依頼が現行案内として残らない | 完了。C-159で最新状態、リンク、古い手動実行依頼の不要化を照合。登録中タスクは維持。 |
| WU-021 | `apply_patch` と読み取りコマンドで画像生成の現状を整理・実装 | 最初の設計案と現状との差をdocs/rendering-pipeline.mdへまとめ、TASK-006の可視表示署名・時間依存差分判定を実装する。関連する古い周期トリガーヘルプも現行仕様に揃える | 初期案の二段階方式を崩さず、現行updateのSTALE取りこぼしを直し、後続バックエンド選定に進める | 実装第一段階完了。設計資料とTASK-006を追加。C-175の形式差分はC-179/C-180で解消し、C-176/C-177のcheck・release build成功。新releaseが周期タスクから適用・読み戻し成功し、次回skipも確認。STALE境界を実際にまたぐ確認はTASK-006に残した。 |
| WU-022 | WebでSlint公式のSoftwareRenderer・ビルド資料を確認 | 初期アーキテクチャ案のSlint候補について、画面なしのCPU描画と編集時コンパイルの実際のAPI・制約を一次資料で確認する | Slintを候補に残す条件と、既存のオフライン依存なし実装との差を判断できる | 完了。2026-12-14に公式資料を確認。`.slint`のビルド時Rust生成と、SoftwareRendererのバッファ描画・インスタンス内dirty-region cacheは確認できたが、静的キャッシュを短命プロセス間で永続化する機能は資料上確認できず。PNGのFast/Fastestの圧縮特性も設計資料に記載。 |
| WU-023 | `clock__curr_time` と `clock.sleep` | releaseバイナリの更新後、登録済み周期タスクが自然に次回起動するのを待つ | タスクが新しいupdateを完了し、必須ログとTask Scheduler結果に成功が残る | 待機ツールは未使用。C-183照会時点で次の自然な周期起動が既にあり、C-182で新releaseのapply・次回skip・exit 0を確認したため待機不要。 |
| UNPLANNED-WU-001 | `view_image` で `プレゼンテーション1.png` を表示 | ユーザー共有の画像を見てラフな配置意図を把握する | 大時計、3週間カレンダー、天気・予定、下部ニュース欄が読み取れる | UNPLANNED。ユーザーが画像を添えて「伝わるかな」と尋ねたため、返答に必要な視覚確認を先に実施した。次回は画像を設計資料へ反映する作業を先に計画する。 |
| WU-025 | `apply_patch` で共有ワイヤーを画像設計とtasksへ反映 | `docs/rendering-pipeline.md` にプレゼンテーション1.pngの配置要件を記録する | ラフの意図が今後の画面実装に引き継がれる | 完了。ユーザー指定の優先順に合わせて時計をTASK-007、カレンダー等をTASK-009へ分割した。色や枠を完成デザインと誤認しない。 |
| WU-026 | `apply_patch` でISSUE-010へフォーカス喪失の影響を追記 | 黒いコンソールの瞬間表示がアクティブアプリのフォーカスを奪い、操作を中断させると明記。課題の目的・完了条件にもフォーカス維持と操作継続を加える | 視覚上の不快さだけでなく、操作性低下を解消対象として追跡できる | 完了。C-185でISSUE-010本文・一覧の反映を確認。タスク実行設定は変更なし。 |
| WU-027 | `apply_patch` で実装順とタスクを組み替え | TASK-007を時計だけの動的画像・定期反映確認に絞り、TASK-008に黒画面/フォーカス問題、TASK-009にカレンダー等の他改善を置く | ユーザーが指定した順序で実装キューと設計資料が揃う | 完了。C-192/C-193で順序とリンクを確認。時計の自然周期反映はC-191/C-196/C-197で確認。 |
| WU-028 | `clock__curr_time` と `clock.sleep` | 新releaseを参照する周期タスクの次回自然起動を待つ | 実行ログに時刻付き壁紙適用・終了コード0が記録される | 完了。60秒待機後、23:51 JSTの自然実行で適用・読み戻し・終了コード0を確認。続く23:52〜23:54もC-196で確認。 |
| WU-029 | `view_image` で `wallpaper.bmp` を表示 | 定期実行で生成された壁紙に現在の日付・時刻が読める形で描かれたか確認する | 更新時刻と画像内時計の対応を目視できる | 完了。画像には `2026/12/14` と `23:52` が表示され、C-196で後続時刻のログと出力更新時刻が一致。 |
| WU-030 | `apply_patch` でスケジュール専用の非表示実行経路を実装・記録 | Windows Script Hostの非表示起動で既存CLIを包み、Task Scheduler Actionをラッパーへ変更する。手動CLIは直接起動のままとする | 黒いコンソールを出さず、updateのJSONL必須ログ、壁紙読み戻し、子プロセス終了コードを保つ | 完了。wscript Actionと同期非表示VBScriptを登録。00:07〜00:22 JSTの自然実行はすべてapply、壁紙パス読み戻し、exit 0。Last Result 0。手動CLI経路は未変更。 |
| WU-031 | `exec_command` + Win32 User32読み取り | 次回自然周期実行の前後で `GetForegroundWindow` を読み、アクティブウィンドウのHWND・プロセスを記録する | 非表示実行中にフォアグラウンドが変わらないか、少なくとも黒いコンソールのHWNDが現れない | 完了。00:09:05〜00:09:54 JSTにHWNDは一定で、00:09:43の自然起動を含んだ。HWNDからプロセス名を解決できなかったためC-214のウィンドウ照会も実施。 |
| WU-032 | `exec_command` + Windows Process API読み取り | 自然周期実行時にwscript/アプリ/コンソールホストのMainWindowHandleとタイトルを定期取得する | 対象タスクの実行中に表示可能なコンソールウィンドウが現れない | 完了。C-214の75秒間にwscript/アプリのウィンドウまたは可視conhostを検出せず。プロセス属性の読み取りのみで画面操作なし。 |
| WU-033 | `apply_patch` でREADME・Issue・完了記録を整合 | READMEとコマンド資料に定期実行時の非表示挙動を追記し、TASK-008/ISSUE-010、進捗メモを実測結果に合わせる | 使用者が更新方法を把握し、完了条件・未確認範囲を管理資料に残せる | 完了。README/commandsに運用方式を追記し、TASK-008完了、ISSUE-010 Closed、for-user進捗を実測に同期した。 |
| WU-034 | `exec_command` と `apply_patch` でTASK-009の設計・実装 | 初期ラフの3週間カレンダー、日ごとの天気・予定、ニュース欄を現在のBMP描画へ段階的に追加する。データはローカルサンプルを使用し、後で入力源を差し替えやすい境界にする | まず画面が生成でき、時刻表示と既存update/署名/定期適用が壊れない | 作業中。コード前にTASK-009、JSON契約、描画API、既存Issueを読み、今の表示技術で扱える最小範囲と後回し境界をdocsへ記録する。 |
| WU-035 | `view_image` で16:9/4:3のカレンダープレビューを表示 | 同じ日本語サンプルを1920x1080と1024x768で描画した画像の文字、余白、週の大小、重なりを目視確認する | 両解像度で今週が強調され、後続週・ニュース・日本語が読める | 完了。両解像度で日本語が表示され、7列・週サイズ差・天気/予定・ニュースに重なりなし。出力先をtargetにし壁紙未変更。 |
| WU-036 | `clock__curr_time` と `clock.sleep` | 新release後の次回自然Task Scheduler実行まで待つ | 空のカレンダー枠が既定画面として生成・適用され、成功ログが残る | 完了。予定時刻を越えて自然起動し、複数回のapply/読み戻し/exit 0、Task Scheduler Last Result 0を確認。手動起動なし。 |
| WU-037 | `view_image` で `wallpaper.bmp` を表示 | 自然周期タスクで生成された既定カレンダーを確認する | 時計と日付行、空データ用プレースホルダーが読める | 完了。自然起動で生成された壁紙を目視し、カレンダーと時刻表示を確認した。 |
| WU-040 | `functions.exec` / `exec_command` で設計資料・実装・Cargoキャッシュを読み取り | 現行の二段階設計、レンダラー/CLI境界、依存なしのオフライン条件、過去のToolUse記録を調査する | XML編集ソースとIRの責務・差し込み点を決める | 完了。XMLパーサー依存はキャッシュになく、既存ドキュメントは形式未定義。出力を絞って実装境界を追加確認する。 |
| WU-041 | `functions.exec` / `exec_command` で設計IssueとRustソースを読む | ISSUE-005/007、レンダラー冒頭、CLI、main、src一覧を確認して既存APIを把握する | TASK-010とXML/IR設計を既存コードに沿って具体化できる | 完了。現在のCanvasとCLI適用経路の責務が分離され、レイアウトIssueは要件のみで形式決定なし。 |
| WU-042 | `functions.exec` / `exec_command` でデータモデル・描画残部・作業管理資料を読む | カレンダー描画とv2スナップショット、CLIオプション、TASK-009、既存レイアウト仕様を照合する | XML v1に必要な意味要素・配置・表示書式と、移行する既存機能を具体化できる | 完了。日付・予定・ニュースのJSON構造はそのまま利用でき、既存v1の項目パネルは別互換経路に維持する。 |
| WU-043 | `functions.exec` / `exec_command` でスケジューラーと進捗置場を読む | Task Scheduler actionが保持するCLI引数と、updateの署名を調べる | 手動と定期実行の双方が同じCompiled Layoutを使うよう変更範囲を決める | 完了。既定IRパスを作業ディレクトリ相対にすれば既存の非表示Actionと引数契約を維持できる。 |
| WU-044 | `apply_patch` で設計資料とTASK-010を更新 | XMLの責務・対応タグ・属性、IRの可読形式、ビルド/実行/適用フロー、受け入れ条件を実装前に明記する | コード着手前に利用者が設計をレビューでき、実装範囲が限定される | 完了。詳細契約と作業順を追加し、README/Issue/旧レイアウト資料の現状差分を更新した。 |
| WU-045 | `functions.exec` / `exec_command` で既存差分と書込・署名関数を読む | `git status`、BMP確定書込関数、update stateと差分署名の周辺コードを調査する | 既存変更を壊さず、出力と壁紙適用の既存保証を維持してレイアウトを差し込める | 完了。git metadataはworkspaceになかったが、rendererとCLIを読みBMP確定書込・update stateを確認した。 |
| WU-046 | `apply_patch` でlayout model、XML parser、IR codecと初期XMLを追加 | 設計済みの要素・属性を別モジュールへ実装し、初期XMLを用意する | XMLは編集時だけ解釈され、再現可能なIRを定期実行から利用できる | 完了。model/source/IRを分割し、単体テストを含めて実装した。 |
| WU-047 | `functions.exec` / `exec_command` でrendererブロックを読む | 変更対象の描画範囲を特定し、小さな差分としてIRのRegion/Styleへ接続する | 既存のカレンダー内容とBMP書込を保ちながら座標と見た目を編集可能にする | 完了。既存カレンダーは単一関数に配置計算を持ち、v1項目表示とBMP writerは別関数。 |
| WU-048 | `apply_patch` でカレンダーレンダラーをIR接続 | コンパイル済みRegionと色/文字サイズを使ってヘッダー・時計・週・ニュースを描く | レイアウト変更がカレンダー出力へ反映され、既存JSONと壁紙適用を保てる | 完了。カレンダー経路の領域座標・ルート色・各コンポーネントの文字サイズをIRから読む。 |
| WU-049 | `functions.exec` / `exec_command` で利用コマンド資料を確認 | CLI helpと既存commands表の配置を調べ、新compile-layoutコマンドを案内する | XML編集後の再コンパイル手順がREADME/commandsに一致する | 完了。compile-layoutとIRの場所、v1/v2データ経路、単体テストコマンドを追加。 |
| WU-050 | `apply_patch` でCLI/rendererをIRに接続 | `compile-layout`を追加し、render/updateの必須IR読込とfingerprint署名、カレンダー描画のレイアウト依存を実装する | 手動と既定の定期更新が同じIRを使い、既存BMP適用経路を維持する | 完了。CLIにcompile-layoutとIR読込/署名を追加。calendar rendererをIR値に接続し、v1描画は残した。 |
| WU-051 | `cargo test --offline` で新規単体テストを実行 | 率値、XML文法、IRシリアライズの層別確認を行う | compile可能で各小さな契約が成立する | 完了。座標テストのケースを修正した後、8件すべて成功。最初の二回は可視性と期待値の問題を検出し、修正した。 |
| WU-052 | `apply_patch` でXMLパーサーのcrate内可視性を調整 | 同一crateのIR往復テストからXMLモデル生成を再利用できるようにする | 外部向けAPIを増やさず層間単体テストがコンパイルする | 完了。`pub(crate)` に限定し、IRモジュールの単体テストが利用可能になった。 |
| WU-053 | `apply_patch` で座標計算テスト入力を修正 | 画面内に収まる25%原点・75%幅/高さを使い、期待値を同じ条件に合わせる | 16:9キャンバス上のパーセント座標計算が意図どおり検証される | 完了。画面端までの75%領域に揃えた。 |
| WU-054 | `view_image` で16:9/4:3プレビューを確認 | 同じJSON v2からIRレイアウトを使って出した2枚を開く | 時計・週サイズ差・日本語・ニュースが領域内に収まり重ならない | 完了。両画像でheader/clock/calendar/newsが所定領域に収まり、21日・日本語予定・ニュース・週の強弱に重なりなし。4:3でも読める。 |
| WU-055 | `clock__curr_time` と `clock.sleep` で次の自然周期を待つ | release更新後の定期タスクを手動起動せずに一回通す | 新コードが自動実行からIRを読み、壁紙設定まで通る | 計画済み。 |
| WU-056 | `view_image` で `wallpaper.bmp` を確認 | 自然実行で設定された実壁紙の時刻とカレンダーを目視する | previewだけでなく実壁紙にも新レイアウトが反映されたと分かる | 完了。実壁紙にXML由来の領域構成と自然起動時刻02:00を確認。wallpaper.bmpはプレースホルダー表示なので外部JSONは未接続。 |
| WU-057 | `functions.exec` で生成IRと現状資料を読み、JSON v1プレビューを生成 | 人が読めるkey=value IR、README/Issue/Task状態、v1互換パスを確認する | 設計資料が実装結果と一致し、既存v1の画像生成が続く | 完了。IRの構造を確認し、v1サンプルBMP生成が終了コード0。READMEの最終範囲説明が古いと判明。 |
| WU-058 | `functions.exec` / PowerShell ScheduledTasks APIで状態を読み取る | `Get-ScheduledTaskInfo`で自然起動タスクのLastTaskResultを照会する | appログのexit 0とTask Scheduler結果0を照合する | 未完了。CIMリソースへのアクセスを拒否された。自然起動ログ側は壁紙読み戻し・exit 0。 |
| WU-059 | `apply_patch` でTASK-010/ISSUE-005と利用資料を最終更新 | 検証結果と未実装のデータ取得を明確に分け、次の作業候補を更新する | 次に行う作業と完了実績がdocs/tasks/issues/for-userに揃う | 初回パッチはパイプライン文書のcontext不一致で全体不適用。 |
| WU-060 | `apply_patch` でREADME/TASK/Issue/for-userの完了記録を個別に更新 | ファイルを分け、現状説明、完了結果、照会できない範囲、次のデータ取得課題を反映する | 古い説明が残らず、次のタスクが明確になる | 完了。README/Issue/TASK/for-userを実測結果と残課題へ同期。 |
| WU-061 | `apply_patch` でXML構造検証の位置情報を改善 | Layout全体の検証エラーを原因コンポーネントの行・列へ結びつけ、回帰テストを追加する | エラー時にデザイナーが直すタグをすぐ見つけられる | 完了。領域違反が該当要素行に結びつき、追加テストを含む9件成功。 |
| WU-062 | `clock.sleep` でrelease置換後の自然Task Scheduler周期を待つ | 最新releaseが既存の非表示定期タスクから実行されるまで待つ | 最終コードがIR読込・壁紙適用・読み戻しで動く | 完了。02:11:43 JSTに自然起動し、壁紙パス一致とアプリ終了コード0を確認。 |
| WU-063 | `apply_patch` で `docs/rendering-pipeline.md` の描画方式と段階を更新 | Slint初期候補と実装済みXML/IR方式を区別し、TASK-010を完了済み段階にする | パイプライン図と次のキャッシュ課題が現在の実装に一致する | 事後記録。C-267の複数資料更新後、独立パッチとして追加。XML/IR方式を反映し、静的背景キャッシュをISSUE-006へ残した。 |
| WU-064 | `apply_patch` で追加テスト件数と最終自然実行時刻を同期 | TASK-010、ISSUE-005、for-userの8件表記を9件へ更新し、最終Release適用を記録する | 進捗資料の数値・実績が最新実測と一致する | 完了。3資料の件数を9件へ、最終自然適用を02:11:43 JSTへ同期した。 |
| WU-065 | `apply_patch` でREADME/パイプライン文書の時制を整える | 実装済みTASK-010を進行形で記している箇所を過去/完了表現にし、README見出しを現在範囲へ変更する | 利用者向けの現状説明が完了実績と一致する | 完了。README見出しを現在の範囲にし、パイプライン文書を完了時制に揃えた。 |
| WU-066 | `functions.exec` / `exec_command` で最終資料の状態を検索する | 9テスト・Done状態・TASK-010完了時制・古い初版見出しの残りを確認する | 最終報告の説明とリンク先の現状が食い違わない | 完了。TASK-010 Done、9件の件数、README現在範囲、パイプラインの完了時制を確認。別作業のIn Progressだけが残る。 |
| WU-067 | `functions.exec` / `exec_command` でISSUE-003、JSON v2、既存data/clock/CLI経路を読む | JSONファイルと現在時刻を描画モデルへ供給する箇所を調べる | TASK-011で無理なく差し替えられるprovider APIを設計できる | 完了。read_dataはJSONファイルを毎回DataSnapshotに正規化し、clockは独立。 |
| WU-068 | `apply_patch` でデータ供給契約、TASK-011、README/Issue参照を記録 | provider実装前に境界・動作・失敗条件を文書化する | 実装と完了条件をレビューできる設計資料と作業項目が揃う | 計画済み。 |
| WU-069 | `functions.exec` / `exec_command` でREADME、ISSUE-003、JSON reader/CLI/rendererを読む | 失敗した文書patchの前提を確認し、provider境界を既存構造に合わせる | 再試行patchが対象ファイルの実際の構成に適合する | 計画済み。 |
| WU-070 | `functions.exec` / `exec_command` でCLI入力関数と必須ログの呼出箇所を検索・閲覧 | provider選択とエラー経路の責任位置を特定する | CLI変更を小さく保ち、既存の開始/完了/失敗ログ規格に従える | 完了。`main.rs` がcommand.started/completed/failedを記録し、CLIがdata.read.started/completedを記録する。 |
| WU-071 | `functions.exec` / `exec_command` でread_render_inputsとreaderテスト部を読む | file providerの既存ログ/失敗挙動とテスト可能な関数境界を確定する | 実装後も既存CLI契約を保てる | 計画済み。 |
| WU-072 | `apply_patch` でprovider仕様、TASK-011、ISSUE-003、README/queueを更新 | 実装を始める前に契約と完了条件をレビュー可能にする | 実装結果を設計と照合できる | 完了。設計と完了条件を実装前に作成した。 |
| WU-073 | `apply_patch` でprovider/readerを別モジュール化しCLIへ接続、単体テストを追加 | JSON供給元とスキーマ解釈を分離し、責任単位で検証する | rendererが取得元に依存せず、既存CLIも動く | 完了。data_provider.rsを追加し、file/empty providerと共有readerをCLIへ接続した。 |
| WU-074 | `functions.exec` / `exec_command` でfmt、test、check、release build、サンプルrenderを実行 | provider境界、後方互換、画像出力を順に確認する | オフラインで実装動作が確認できる | 完了。17件の単体テスト、check、release build、v1/v2サンプル描画が成功。 |
| WU-075 | `apply_patch` で実績・テスト結果・次の外部source作業を文書化 | 検証後の状態をTASK/ISSUE/READMEへ同期する | 作業キューと実装状態が一致する | 完了。TASK-011、provider仕様、README、ISSUE-003、for-userを実装結果に同期。 |
| WU-076 | `functions.exec` / `exec_command` でJSON v2契約、sample、Task Scheduler実装/CLI契約を読む | 日次天気生成バッチと毎分壁紙更新の責務・ファイル接続を定める | 既存データや定期更新を上書きしない設計にできる | 完了。現行v2は予定/天気/ニュース一体、壁紙タスクは指定JSONを毎回再読込。 |
| WU-077 | `web__run` でGNews、NewsAPI、Google News RSSの公式仕様・利用条件を比較 | 日本語ニュースを日次バッチで取り込むAPI/RSSを選ぶ | 対象言語/国、認証、更新頻度、表示条件が実装に適する | 完了。GNewsはlang=ja/country=jp、無料枠100回/日・最大10件・12時間遅延。NewsAPIのcountry選択肢は現仕様でUSのみ。 |
| WU-078 | `apply_patch` でニュース/天気日次バッチ仕様とTASK-012を記録 | API調査結果を反映し、実装前に出力・保持・スケジュール仕様を決める | 取得元と壁紙更新の間に検討済みの契約ができる | 完了。設計・TASK-012・README/ISSUE/for-userを作成。 |
| WU-079 | `functions.exec` / `exec_command` でCargo依存、JSON parser、隠し起動wrapper、ログ規格を読む | Rust標準機能でのHTTPS取得可否と安全な日次実行経路を判断する | 実装を環境と既存設計に合わせられる | 完了。追加crateなし、共有可能なJSON parser、既存logger/hidden wrapperを確認。 |
| WU-080 | `functions.exec` / `exec_command` でcurl.exe、カレンダー日付、時計、JSON値変換を確認 | ネットワーク呼出・ローカル日付の実装前提を決める | 実装を標準Windows環境で動かせる | 完了。curl.exeが利用可能、21日分日付は既存CalendarDateで組み立て可能。 |
| WU-081 | `web__run` でGNews/Open-Meteo公式利用条件と表示クレジット要件を確認 | 取得データを表示する際の帰属表示や利用制限を設計へ含める | 日次バッチの出力・画面・READMEが利用条件に沿う | 完了。Open-MeteoはCC BY 4.0帰属必須、GNews Freeは非商用かつ12時間遅延、API帰属は任意。 |
| WU-082 | `functions.exec` / `exec_command` でCLI option parser、Scheduler XML、Logger APIを読む | 新コマンドと日次スケジュール登録を既存実装へ適合させる | 既存壁紙タスクを変えず別日次タスクを追加できる | 完了。別task nameの日次XML trigger、CLI option parser、必須ログAPIを確認。 |
| WU-083 | `functions.exec` / `exec_command` で.gitignoreの有無とexamples/toolsの既存ファイルを確認 | 生成データを追跡対象にせず既存fixture/wrapperの配置を確認する | 生成物と設定がリポジトリへ誤登録されない | 事後記録。先行patchが不適用で、次の編集対象確認として実行した。 |
| WU-084 | `apply_patch` でJSON API response parse、refresh-data、日次タスク登録、fixture testsを実装 | 外部取得・JSON生成・定期起動を既存Rust appに追加する | 一日一回の取得JSONを壁紙タスクが読み込める | 完了。refresh-data、別日次Task Scheduler操作、JSON v2 merge/attributionを追加。 |
| WU-085 | `functions.exec` / `exec_command` でCalendarSnapshot構築とnews領域の描画箇所を読む | Open-Meteo帰属表示のJSON値と描画位置を定める | CC BY 4.0 creditを壁紙に表示できる | 完了。JSON v2任意フィールドに保持し、ニュース欄下端へ表示する設計にした。 |
| WU-086 | `functions.exec` / `exec_command` で日次更新テストを実行 | API parser/mergeと既存CLIのコンパイルを確認する | 単体テストと型検査前に接続漏れを検出できる | 失敗。CLIからcrate rootのdata_refresh moduleが見えず、import追加が必要。 |
| WU-087 | `apply_patch` でcli.rsへ `use crate::data_refresh;` を追加 | compilerで見つかったmodule scopeの接続漏れを修正する | refresh-data commandがcompileできる | 完了。 |
| WU-088 | `functions.exec` / `exec_command` でfmtと単体テストを再実行 | import修正後にAPI parser/mergeと既存機能を確かめる | refresh実装が既存回帰を起こさずcompile/testできる | 完了。rustfmtと22件の単体テストが成功。 |
| WU-089 | `functions.exec` / `exec_command` でRelease CLI helpを表示 | 新規更新/Task Schedulerコマンドを利用者向けUsageに反映できているか確認する | CLI command名と引数が正しく見える | 完了。refresh-dataと3つのdaily schedule commandを確認。 |
| WU-090 | `apply_patch` でJSON v2仕様、コマンド文書、README、Task/Issue/for-user/loggingを同期 | fixture検証後に運用手順と未完了条件を正確に伝える | 実装と文書が一致する | 完了。ライブ設定待ちを除く実装・検証状況を同期。 |
| WU-091 | `functions.exec` / `exec_command` でReleaseから既存JSON v2 sampleをrenderする | new optional attribution field後も既存v2互換画像生成を確認する | 既存入力からBMP生成が成功する | 完了。既存JSON v2 sampleから6,220,854 bytesのBMPを生成した。 |
| WU-092 | `apply_patch` でローカルのignored data-sources.iniに仮地点を設定 | 利用者指定に沿って東京駅のテスト地点を使う | API検証のための座標設定ができる | 完了。東京駅（35.6812,139.7671）、Asia/Tokyoを設定。 |
| WU-093 | `functions.exec` / `exec_command` でGNEWS_API_KEYのユーザー環境変数の存在だけ確認 | API keyが使えるかを値の表示なしで調べる | 秘密値を出さずにライブ確認の可否が分かる | 計画済み。 |
| WU-094 | `functions.exec` / `exec_command` でcurl config stdinからOpen-Meteoを呼び出す | 東京の予報APIが返ることを確認する | HTTPS経路とレスポンス形状が実際の環境で使える | 失敗。sandboxのDNSでapi.open-meteo.comを解決できなかった。 |
| WU-095 | `functions.exec` / `exec_command` にrequire_escalatedを指定して公開Open-MeteoをGETする | 実行環境のネットワーク制限を越えてAPI経路を検証できるか確認する | ライブweather fetchの可否が分かる | 完了。東京3日予報を取得し、curlのstdin設定が動作。 |
| WU-096 | `apply_patch` でOpen-Meteoライブ確認と残るGNews API key設定をTask/Issue/for-userへ記録 | 仮地点で確認できた範囲と未完了条件を切り分ける | TASK-012の状態が正確になる | 完了。Open-Meteoは実取得済み、GNewsキーとfull batch/Task Schedulerは未確認。 |
| WU-096 | `apply_patch` でOpen-Meteoライブ確認と残るGNews API key設定をTask/Issue/for-userへ記録 | 仮地点で確認できた範囲と未完了条件を切り分ける | TASK-012の状態が正確になる | 計画済み。 |
| WU-033 | `apply_patch` でREADME・Issue・完了記録を整合 | READMEとコマンド資料に定期実行時の非表示挙動を追記し、TASK-008/ISSUE-010、進捗メモを実測結果に合わせる | 使用者が更新方法を把握し、完了条件・未確認範囲を管理資料に残せる | 作業中。実行・フォーカス・ウィンドウ観察の結果にない事項を成功と断定しない。 |
| WU-005 | Microsoft公式資料のWeb検索 | `SystemParametersInfoW`のアクセス拒否を避け、ログオン中ユーザーの対話セッションでアプリを起動する非GUI手段を調べる | Task Schedulerの対話型実行が利用可能なら、短命タスク経由でアプリを起動する手順が確認できる | 完了。`TASK_LOGON_INTERACTIVE_TOKEN`は既存の対話セッションでのみ実行、アクションには作業フォルダーを指定可能。`SPI_GETDESKWALLPAPER`で現在パスを読み戻せる。 |
| WU-006 | `apply_patch` で一時実行スクリプトを追加 | `tools/apply-wallpaper-interactive.ps1` に、重複しない一時Task Scheduler登録・実行・結果判定・必ず削除する処理を書く | 既存アプリを対話型トークンで起動し、`command.completed` または原因付き失敗を判定できる | 作成・確認済み。実行時にScheduledTasks/CIMアクセスが拒否され、アプリ起動に至らず。 |
| WU-007 | `apply_patch` で `src/wallpaper.rs` を変更 | 壁紙設定API成功後に `SPI_GETDESKWALLPAPER` を呼び、要求パスと一致するかを検証する | APIの成功に加えて、Windowsが返す現在の壁紙パスを照合できる | 変更後にリリースビルド。一致しない場合は更新失敗としてログへ出し、成功扱いしない |
| WU-008 | `apply_patch` で実行計画表の列を修正 | 予定／実績／副作用の列を分けて、直近の実行履歴を正しく記録する | すべての計画行が同じ列数になる | 差分を読み返し、計画と記録の誤記がないことを確認 |
| WU-009 | `apply_patch` でセッション壁紙API確認スクリプトを追加 | `tools/try-session-wallpaper.ps1` に、`SPIF_SENDCHANGE`のみで設定して`SPI_GETDESKWALLPAPER`で読み戻す手順を定義する | 永続化フラグを除けばAPIが利用可能か切り分けられる | 作成・読み返し済み。SPI_SETもアクセス拒否となり、パスは変更されなかった。 |
| WU-010 | `apply_patch` でレジストリ変更通知スクリプトを追加 | `tools/apply-wallpaper-registry.ps1` に壁紙パス書き込み、WM_SETTINGCHANGE通知、SPI_GET照合と失敗時の復元を定義する | OSから対象パスが読み戻せた場合のみ成功を報告できる | 作成・読み返し済み。HKCUへの書き込みが拒否され、設定変更前に停止した。 |
| WU-011 | Microsoft公式資料のWeb検索 | `IDesktopWallpaper`の壁紙設定・読み戻しAPIが利用可能か調べる | `SystemParametersInfoW`とは別のネイティブ経路が公式に確認できれば、読み戻し付きで試す | 完了。Windows 8以降のデスクトップアプリでSetWallpaper/GetWallpaperが利用できることを確認。公式資料へのリンクは下記。 |
| WU-012 | `apply_patch` でCOM適用スクリプトを追加 | `tools/apply-wallpaper-com.ps1` に既存壁紙の取得、SetWallpaper、GetWallpaperによる一致確認と失敗時の復元を定義する | COM経路で適用できる場合、Windowsが返す壁紙パスを照合できる | 作成・読み返し完了。C-039でCOM class factoryが0x80070005を返し、変更前に停止。 |
| WU-013 | `functions.exec` で利用可能ツールの説明を検索 | `mcp__codex_tui` にCLI実行環境への接続機能があるか調べる | 適切な非GUI手段があれば次の実行方法を判断できる | 完了。ツールはCodexタスク／worktree管理用で、PowerShellプロセスへの接続機能はない。 |
| UNPLANNED-01 | `apply_patch` による事後ドキュメント更新 | TASK-001、作業キュー、コマンド仕様、for-user報告を実行結果に合わせて更新 | ブロッカーと次の実行条件が一か所ずつ分かる | 完了。COM試行後に直ちに記録を直す必要があり、事前ToolUse計画を作らず更新した。次回は適用試行の計画に結果記録のToolUseも含める。 |

## 調査した公式資料

- [Task Scheduler: TASK_LOGON_INTERACTIVE_TOKEN](https://learn.microsoft.com/en-us/windows/win32/api/taskschd/ne-taskschd-task_logon_type)
- [New-ScheduledTaskAction -WorkingDirectory](https://learn.microsoft.com/en-us/powershell/module/scheduledtasks/new-scheduledtaskaction)
- [SystemParametersInfoW: SPI_GETDESKWALLPAPER / SPI_SETDESKWALLPAPER](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow)

## WU-097 — ニュース取得元のキー不要候補調査（事後記録）
web__runでNHK RSSとYahoo!ニュースRSSの提供条件を確認。NHKの日本語RSSが動作中として公開されており、Yahoo!は公式説明に見出しRSSを掲げる一方、一覧の条件で個人利用に限定し、公開アプリ/再配信を禁止。利用者の「APIキー不要の候補はないか」という質問に即答するため、ToolUse計画を先に書けなかった。次回は調査ToolUseを開始前計画へ含める。

## WU-098 — RSS取得の置換実装（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `apply_patch` | `src/rss.rs`、`src/data_refresh.rs`、RSS fixture、README、日次更新設計、TASK-012/ISSUE-003、for-user、ログへNHK RSSとキー不要運用を反映 | fixture testsを含む全機能がAPIキー不要のニュース更新経路になる | parserの受容形式はNHK RSSに限定。fixture/build/live取得のいずれかが崩れたら壁紙適用/タスク登録に進まず、旧JSONを保持して原因を記録する |

## WU-099 — 生成壁紙プレビューの視認確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | `target/nhk-news-preview.bmp` を目視し、NHK見出し/天気/カレンダーを描画したBMPが空白や欠損でないか確認 | 画面全体が1920x1080で描画され、ニュース欄に実データがある | 画像を開けない/欠損が見える場合は壁紙適用とTask Scheduler変更を止める |

WU-098実績: 完了。RSS 2.0 parser、NHK fixture、GNews依存除去、設計/README/TASK/ISSUE/利用者向け資料を更新。テスト25件、ライブ更新、非表示スケジュールを確認。

WU-099実績: 完了。BMPプレビューにカレンダー、16日天気、NHKニュース見出し3件が描画されていることを目視確認。

## WU-100 — 時計サイズのXML編集（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `apply_patch` | layouts/calendar-dashboard.xmlの時刻フォントを拡大し、行/領域寸法を必要に応じ調整 | compile-layoutが成功し、日時欄の責務を保つ | XML検証失敗か、他コンポーネントへの意図しない変更があればrender/updateへ進まず戻す |

## WU-101 — 大きくした時計のプレビュー確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/clock-larger-preview.bmpを目視し、時刻の読みやすさとヘッダー/日付との間隔を見る | 時刻が大きく、日付や画面端と重ならない | 切れ/重なりがあれば値を再調整し、task runを止める |

WU-100実績: 完了。時計の時刻文字サイズを4.50%から6.00%に変更し、XMLをIRへコンパイル。最初の一括patchは存在しない重複サンプル行を想定して失敗したが、ファイル全体は変更されず、C-340で実行箇所を確認してから適用した。

WU-101実績: 完了。プレビューの時刻が日付・ヘッダー・画面端に重ならないことを目視確認。壁紙へ適用後の読み戻しも成功。

## WU-102 — 時計サイズの2回目のXML調整（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `apply_patch` | layouts/calendar-dashboard.xmlと設計例の日付/時刻サイズを2.00%/8.50%へ変更 | 時刻・日付の描画領域が約2倍になり、既存時計枠に収まる | XML compile failureまたは他の領域が変わった場合は適用しない |

## WU-103 — 約2倍サイズ時計のプレビュー（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/clock-double-area-preview.bmpで日付/時刻の切れと隣接領域を確認 | 時計が約2倍、他コンテンツは現状維持 | 文字の切れ/重なりがあれば壁紙更新タスクを起動しない |

WU-102実績: 完了。日付2.00%・時刻8.50%へ拡大してXML/IRを同期。compile-layoutとrenderが成功。

WU-103実績: 完了。時計は枠内に収まり、日付・カレンダー・ニュースと重ならない。Task Schedulerで反映し、Last Result 0とWindowsの壁紙パス読み戻し一致を確認。

## WU-104 — 左上ヘッダー表示の非表示化（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `apply_patch` | dashboard.iniと必要なheader描画コード/テストを更新し、空文字時にヘッダー枠全体を描かない | 左上のタイトル/サブタイトル/空パネルが消える | 設定loaderで空値が扱えない、または他の画面要素に影響する場合は止める |

## WU-105 — ヘッダーなしプレビュー確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/header-hidden-preview.bmpを目視し、左上が背景色になり他の領域が変わらないか確認 | 左上に文字/パネルが残らず、時計が維持される | 文字の残り、レイアウト破綻、他領域の欠落があればtask runを止める |

WU-106実績: Microsoft LearnのGetSystemPowerStatus仕様でAPI成功/失敗の戻り値を確認し、SYSTEM_POWER_STATUSのBatteryFlag 128がsystem batteryなしであることを確認。BatteryLifePercentが不明時の扱いを併せて確認。[GetSystemPowerStatus](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getsystempowerstatus) / [SYSTEM_POWER_STATUS](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-system_power_status)

## WU-107 — Windows Bluetooth機器の残量取得API調査（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `web__run` | Microsoft公式資料でBluetooth LE Battery Service、Windowsデバイス列挙のBatteryLife property/APIを調べる | 取得可能な機器条件、APIと必要権限が判明 | 公式根拠がなく、安定した手段が確認できなければ実装方式を確定しない |

WU-107実績: Microsoft LearnでBLE GATT clientのWindows APIと、Bluetooth accessoryのBattery Service (LE) / HFP battery indicators (BR/EDR)を確認。機器が標準の電池報告方式を実装する場合に取得可能。[Bluetooth GATT Client](https://learn.microsoft.com/en-us/windows/apps/develop/devices-sensors/gatt-client), [Bluetooth accessory battery profiles](https://learn.microsoft.com/en-us/windows-hardware/design/accessory-guidelines/bluetooth-accessory-guidelines/bluetooth-accessory-guidelines-battery-profiles-services)

WU-108実績（追加探索・事前計画なし）: device property system経由でWindowsが受け取ったBluetooth残量を読む方法を探し、PnP device property key `{104EA319-6EE2-4701-BD47-8DDBF425BBE5}, PID 2` が公開実装で使用されることを確認。公式仕様としての公開は確認できず、実装前にWindows SDK headerまたは公式Property Systemとの適合確認が必要。[System.Devices.BatteryLife property overview](https://learn.microsoft.com/en-us/windows/win32/properties/devices-bumper)

## WU-109 — 接続状態を判定するWindows PnP property調査（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `web__run` | Microsoft LearnでPnPのIsConnected/DevNodeStatus property keyと接続状態の意味を調べる | 接続中フィルターに使える公式プロパティが確認できる | propertyの値や意味が公式確認できなければ接続判定を実装しない |

## WU-110 — Bluetooth PnPノードの接続状態判定（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `web__run` | Microsoft LearnでCM_Get_DevNode_StatusとDN_DEVICE_DISCONNECTEDを確認する | PnP列挙で接続中デバイスを除外可能 | 接続/切断の状態定義が確認できなければ状態を推測しない |

WU-109実績: Microsoft LearnでDeviceInformationの`System.Devices.Aep.IsConnected`が接続状態を表すプロパティであることを確認。ただし、WinRT AEPオブジェクトとSetupAPI devnodeを同一視するのは避け、PnP node statusの別APIを調査する。

WU-110実績: Microsoft LearnのCM_Get_DevNode_Status資料でstatus bit flagsを取得できることを確認。無線機器が通信範囲外の際に「disconnected」状態を表すWindowsのPNP flag資料も確認。C-354でSDK headerに`DN_DEVICE_DISCONNECTED`があることが確認できたため、同bitで接続filterを実装可能。[CM_Get_DevNode_Status](https://learn.microsoft.com/en-us/windows/win32/api/cfgmgr32/nf-cfgmgr32-cm_get_devnode_status), [wireless disconnected state](https://learn.microsoft.com/en-us/windows-hardware/drivers/kernel/handling-an-irp-mn-surprise-removal-request)

## WU-111 — Bluetoothバッテリーprovider実装（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `apply_patch` | PnP battery provider、CLI接続、header描画、単体テスト、docs/tasks/issuesをまとめて追加 | Windows PnPが保持する接続中Bluetooth機器のbattery一覧を、headerへ描画できる | ABI定義/SDK確認と矛盾する場合、または変更範囲が予定を逸脱する場合は停止 |

## WU-112 — Bluetooth battery fixture preview目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/bluetooth-battery-preview.bmpで2機器名と割合の位置/文字切れ/他領域との重なりを確認 | 左上headerにヘッドホン86%とキーボード72%が並び、既存時計/カレンダーが維持される | 行が切れる、重なる、または他領域が壊れていればTask Scheduler反映を止める |

WU-112実績: fixture previewを目視。左上に「ヘッドホン 86%」「キーボード 72%」が2行で表示され、時計/日付/カレンダー/ニュースに切れや重なりはない。

## WU-113 — 接続中Bluetooth機器の実データ表示確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/bluetooth-empty-device-preview.bmpを見て、PnPから実取得したBluetooth機器名/残量が左上へ出ているか確認 | 実データ2行が読め、他領域に重ならない | 機器名/割合が欠落・切れる・他領域を壊す場合は壁紙更新を止める |

WU-113実績: native release renderが読み取った実データ2行を確認。機器名/残量がheader内に収まり、時計・カレンダー・ニュースに重なりなし。値そのものはログ文書へ転記しない。

## WU-114 — 適用済み壁紙の最終目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | wallpaper.bmpで適用済み画像のBluetooth行と既存領域を確認 | 実機2台の行が左上にあり、他コンテンツが維持される | 行/既存コンテンツに欠落や重なりがあれば完了にしない |

WU-114実績: 適用済み`wallpaper.bmp`を目視。Bluetooth機器2行、時計、カレンダー、天気、ニュースが表示され、切れ/重なりなし。

WU-111実績: SetupAPI/CM PnP providerを追加。fixture表示に加えて、release renderで実機Bluetooth batteryデータ2件の読取・描画を確認。

## WU-115 — batteryゲージ追加実装（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `apply_patch` | headerに独自矩形battery gaugeを追加し、threshold testsとTASK-014/資料を更新 | Unicode絵文字に依存せず残量が絵で伝わる | headerの配置可能サイズを超える場合は実装を調整 |

## WU-116 — 実データbattery icon preview確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | 適用済みwallpaper.bmpで赤(低残量)/緑(十分)ゲージと機器名/割合を確認 | 2台の値に対応した色・残量fillで他表示と重ならない | iconが見えない、残量比例が逆、又は他表示が崩れたら再適用しない |

## WU-117 — battery gauge preview目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/bluetooth-gauge-preview.bmpでbattery icon色/fill、行間、文字との重なりを確認 | 20%行は赤で短いfill、82%行はaccent色で長いfill | 数値とfillが不一致、アイコン潰れ、既存レイアウトとの重なりがあれば適用しない |

WU-117実績: 実データpreviewで20%は赤・短いfill、82%はaccent色・長いfillを確認。文字、時計、カレンダー、ニュースに重なりなし。

WU-115実績: Battery iconはBMPの矩形描画で実装。Unicode絵文字/カラーfontは使用しない。
WU-116実績: 適用済みwallpaper.bmpで20%の赤い短いfill、82%のaccent色の長いfill、機器名/割合、他領域の維持を確認。
WU-117実績: release previewでも同じ残量段階と配置を確認。

## WU-118 — 週並び替えpreview目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/calendar-side-by-side-preview.bmpで今週全幅/来週と再来週が各半幅横並びになるか確認 | 3週の範囲、日付、天気、予定、ニュースが切れ/重なりなく読める | 将来週の文字が潰れる、週が欠ける、ニュースと重なる場合は壁紙更新を止める |

WU-118実績: previewを目視。今週は全幅、来週と再来週は下段に各半幅で横並び。3週分の曜日/天気/予定なし表示とニュース欄が欠けず、領域間の重なりなし。

## WU-119 — 適用済み週配置の目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | Task Scheduler適用後のwallpaper.bmpで週配置と他領域を確認 | preview同様に今週全幅、来週/再来週半幅、既存表示が維持される | 週の欠落、文字切れ/重なり、previewとの差があれば完了にしない |

WU-119実績: 適用済み`wallpaper.bmp`を目視。今週全幅、来週/再来週が半幅横並びで、時計・Bluetooth残量・天気・ニュースも欠落/重なりなし。

## WU-120 — 上段25%/下段75% preview目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/calendar-short-current-week-preview.bmpで上段の高さと下段2週の高さ、文字切れを確認 | 今週がカレンダー領域の約25%、来週/再来週が残り約75%を使い、既存領域と重ならない | 上段が読めない、未来週が窮屈、またはニュース/時計へ重なる場合は適用しない |

WU-120実績: previewを目視。今週が約25%、未来週2パネルは下段の約75%を全高で使用。日付・天気・予定が見え、ニュース欄との重なりなし。

## WU-121 — 適用済み上下段高さの目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | Task Scheduler適用後のwallpaper.bmpで週領域の高さを確認 | 上段約25%、下段約75%で、来週/再来週の各週は半幅横並び、既存表示は維持 | previewとの差、欠落、文字切れ/重なりがあれば完了にしない |

WU-121実績: 適用済み`wallpaper.bmp`を目視。今週は上段約25%、来週/再来週は下段の残り約75%を各週が使用。7日タイル、時計、Bluetooth残量、ニュースに重なりなし。

## WU-122 — 訂正後75/25高さ配分preview目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/calendar-week-height-corrected-preview.bmpで上段/下段の高さを確認 | 今週がカレンダー領域の75%、未来週2つが下段25%で半幅横並び | 週の情報が欠ける、他領域と重なる場合は適用しない |

WU-122実績: previewを目視。今週が上段75%、来週と再来週が下段25%の左右半幅で、曜日/天気/予定が各領域に収まり、ニュースと重なりなし。

## WU-123 — 訂正後の適用済み画像確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | Task Scheduler適用後のwallpaper.bmpで75/25の上下段を確認 | 今週75%、来週/再来週それぞれ25%高、時計/ニュース等を維持 | previewとの差、文字切れ、欠落/重なりがあれば完了にしない |

WU-123実績: 適用済み`wallpaper.bmp`を目視。今週75%、来週/再来週の下段は各半幅・25%高で、時計、Bluetooth残量、ニュースとの欠落/重なりなし。

## WU-124 — 下段50%高preview目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/calendar-bottom-row-half-height-preview.bmpで上下段の高さと読みやすさを確認 | 今週50%、来週/再来週それぞれ50%高の横並び、他領域に重なりなし | 週情報の欠落/切れ、ニュースとの重なりがあれば適用しない |

WU-124実績: previewで今週50%、未来週パネル各50%高を確認。日付・天気・予定とニュースに欠落/重なりなし。

## WU-125 — 下段50%高の適用済み画像確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | Task Scheduler適用後のwallpaper.bmpで上下段の高さを確認 | 今週50%、未来週の下段50%、他の表示を維持 | previewとの差や欠落/重なりがあれば完了にしない |

WU-125実績: 適用済み`wallpaper.bmp`を目視。今週50%、来週/再来週は下段で各半幅・50%高。時計、Bluetooth残量、天気、ニュースに欠落/重なりなし。

## WU-126 — 50/25高さpreview目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/calendar-week-50-25-preview.bmpで今週/未来週の高さと下端揃えを確認 | 今週50%、未来週25%高・各半幅、未来週はカレンダー下端、他表示に重なりなし | 週情報の欠落/切れ、位置の意図違い、ニュースとの重なりがあれば適用しない |

WU-126実績: previewを目視。今週は全幅・高さ50%、来週/再来週は各半幅・高さ25%でカレンダー最下部に配置。上下段間に25%の余白があり、ニュースや時計との重なりなし。

## WU-127 — 50/25配分の適用済み画像確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | Task Scheduler適用後のwallpaper.bmpで配置/面積を確認 | 今週の面積が来週・再来週それぞれの4倍で、未来週が下端に並ぶ | previewとの差、欠落/重なりがあれば完了にしない |

WU-127実績: 適用済み`wallpaper.bmp`を目視。今週は全幅・高さ50%、未来週2週は各半幅・高さ25%で最下部揃え。上下段間の余白があり、時計/天気/ニュースとの重なりなし。

## WU-128 — 下段33.33%高preview目視確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | target/calendar-future-row-taller-preview.bmpで下段の高さ、上下段接続、面積比を確認 | 今週66.67%、未来週33.33%高で間に隙間なし、今週面積が各未来週の約4倍 | 面積比違い、他領域との重なり、文字欠けがあれば適用しない |

WU-128実績: previewで今週66.67%・未来週33.33%高を確認。未来週の2パネルはカレンダーの最下段で横並び、上下段の隙間なし。今週面積は各未来週の約4倍で、ニュースと重なりなし。

## WU-129 — 下段拡張版の適用済み画像確認（実行前計画）
| ToolUse | 対象・目的 | 予想 | 停止条件 |
|---|---|---|---|
| `view_image` | Task Scheduler適用後のwallpaper.bmpで下段の高さを確認 | 今週66.67%、未来週33.33%高、今週の面積は各未来週の約4倍 | previewとの差、欠落/重なり、意図しない隙間があれば完了にしない |
