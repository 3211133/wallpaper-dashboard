# Bluetooth機器バッテリー表示 v1

左上のヘッダー領域に、Windowsが受け取っているBluetooth機器の電池割合を表示する。対象は接続中のヘッドホン、キーボードなど。PC本体の電池情報は使わない。

## 取得

- SetupAPIで現在存在するPnPデバイスを列挙し、Bluetooth device instance (`BTH...`) のみを対象にする。
- `CM_Get_DevNode_Status`で切断フラグのある機器を除外する。
- Windows Bluetooth stackがPnP propertyとして公開している電池割合とfriendly nameを読む。アプリ自身がBluetooth接続したり、機器へデータを書き込んだりはしない。
- 取得できる割合は0〜100のbyteのみ。値が存在しない、範囲外、読み取り失敗の場合は表示しない。
- APIから返った名前が同じで割合も同じ行は重複排除する。

## 表示・更新

- calendar v2の左上に `機器名  割合%` を1行ずつ表示する。
- 各機器名の前にBMPへ直接描く電池ゲージを置く。20%以下は赤、21〜50%は黄、51%以上はlayout accentで塗る。
- 収まらない場合は表示行の最後を `ほかN台` に置き換える。機器が1台も取れないときはヘッダー背景ごと描かず、従来の固定タイトル/サブタイトルも出さない。
- legacy JSON v1 rendererにはBluetooth表示を追加しない。
- 定期更新ごとに値を読み直す。calendar rendererのupdate fingerprintには機器名・割合・件数を含める。
- `-debug`では読み取り開始/完了と件数だけを記録する。機器名や電池割合はログに出さない。
- アイコンはUnicode文字ではなくBMPへ直接描画する。20%以下は赤、21〜50%は黄、51%以上はlayout accent色。

## 制約と確認

Windowsが電池情報を公開するBluetooth機器に限る。Bluetoothアクセサリ側がLE Battery ServiceまたはClassic Bluetooth HFP battery indicationを実装していない場合、Windowsにも残量がなく、この表示にも出ない。Windows SDKにはBluetooth battery propertyの名前付き定義がないため、PnP property keyのGUID/PIDをprovider内にまとめている。release版が実データ2件を取得して描画することと、定期タスクから壁紙へ適用されることを確認した。未対応機器や他のBluetooth driverでの挙動はISSUE-011に残す。

取得値の範囲判定、表示行、行あふれは単体テストする。Windows API経由の実機検証は、ヘッドホン/キーボードが接続され、battery値をWindowsが公開する環境で行う。
