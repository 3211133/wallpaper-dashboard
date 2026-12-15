# Bluetooth機器のバッテリー表示

時計の左に、Windowsが受け取っているBluetooth機器の電池残量を、機器の種類を表す絵と一緒に並べる。PC本体の電池情報は使わない。

## 取得

- SetupAPIで現在存在するPnPデバイスを列挙し、Bluetooth device instance（`BTH...`）だけを対象にする。
- `CM_Get_DevNode_Status` で切断フラグのある機器を除外する。
- Windows Bluetooth stackがPnPプロパティとして公開している電池割合（0〜100のbyte）と名前を読む。値がない、範囲外、読み取り失敗の機器は表示しない。アプリ自身がBluetooth接続したり、機器へ書き込んだりはしない。
- 同じ物理機器（`DEVPKEY_Device_ContainerId` が同じ）が複数のプロファイルで現れたときは1つにまとめる。

## 種類の決め方

1. `bluetooth-devices.ini`（プロジェクト直下、任意）に機器名の先頭部分が書かれていれば、それに従う。`hide` と書いた機器は表示しない。書式は [examples/bluetooth-devices.ini.example](../examples/bluetooth-devices.ini.example) を参照。
2. なければ、Windowsが持つ機器カテゴリ（`DEVPKEY_DeviceContainer_Category`。例：`Input.Keyboard`、`Input.Mouse`、`Audio.Headphone`）から決める。
3. カテゴリが `Unknown` でも、クラシックBluetoothの音声プロファイル（ハンズフリー、A2DPなど）の機器はヘッドホンとみなす。
4. どれにも当たらなければ「その他」（Bluetoothマーク）。

この環境では、Keychron Nape Pro・MX Master 3S（マウス）とEPOMAKER EK21（キーボード）はWindowsのカテゴリで判定できた。Node 75（キーボード）とLE_ATH-M50xBT2（ヘッドホンのBLE側）は `Unknown` だったため、設定ファイルで指定している。

## 表示・更新

- 種類はキーボード、マウス、ヘッドホン、ゲームパッド、その他の順に並べ、領域の右端から左へ詰める。収まらない機器は描かない。
- 各機器は絵、残量ゲージ、割合（時計と同じドット数字）の3段。20%以下は赤、21〜50%は黄、51%以上はlayout accentで塗る（割合の文字も50%以下は同じ色）。
- 機器が1台も取れないときは何も描かない。
- 毎回の更新で読み直す。`update` の変更判定には機器名・種類・割合・件数を含める。
- `-debug` のログには種類と割合だけを出し、機器名は出さない。

## 測る間隔

時計のために壁紙は毎分描き直すが、電池残量とPCの状態は5分おきにだけ読み直す（`src/sensors.rs`）。間は `data/sensors-cache.txt` の前回値を使う。`bluetooth-devices.ini` を書き換えたときも、反映は最大5分遅れる。すぐ反映したいときはこのファイルを消す。毎分の更新は、測る回が約0.35秒、前回値を使う回が約0.05秒。
