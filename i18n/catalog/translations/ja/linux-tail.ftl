linux.cli.agreewithoutbeingasked = 確認を求められずに同意する

linux.cli.anothercopyofthesolstoneappisalreadyrunning = このアカウントでsolstoneアプリの別のコピーがすでに実行中のため、このコピーは起動しませんでした。もう一方のコピーを停止して、もう一度お試しください。

linux.cli.browserendpointisnottrusted = ブラウザのエンドポイントは信頼されていません

linux.cli.cachedays = { $count ->
   *[other] { $count }日分
}

linux.cli.cachesegments = { $count ->
   *[other] 区間{ $count }個
}

linux.cli.cachesummary = { $ws1 }{ $segments } ({ $days })、{ $size } MB

linux.cli.cachex = キャッシュ:{ $ws1 }{ $value1 }

linux.cli.cachexnotcreatedyet = キャッシュ:{ $ws1 }{ $value1 } (まだ作成されていません)

linux.cli.commandoutputexceededitsbound = コマンドの出力が上限を超えました

linux.cli.commandtimedout = コマンドがタイムアウトしました

linux.cli.configupdateerrorx = 構成を更新できませんでした: { $error }

linux.cli.configx = 構成: { $value1 }

linux.cli.confirmyourjournalsmarkexitcodes0pairedand = ジャーナルのしるしを確認します。{ $ws1 }終了コード:{ $ws2 }0{ $ws3 }ペアリングと確認が完了、または確認済み{ $ws4 }1{ $ws5 }未ペアリング、変更なし、またはターミナルなし{ $ws6 }2{ $ws7 }使い方のエラー{ $ws8 }5{ $ws9 }保留中

linux.cli.couldnotdiscardthebrowserpagesx = ブラウザのページを破棄できませんでした: { $error }

linux.cli.couldnotstartx = 起動できませんでした: { $error }

linux.cli.couldntkeepthatlinkforthe = ウィンドウで使うためのリンクを保存できませんでした: { $error }

linux.cli.credentialabsent = 認証情報がありません

linux.cli.discardfailed = 破棄できませんでした

linux.cli.discardreplytoolarge = 破棄の応答が大きすぎます

linux.cli.discardwaitingbrowserpages = 待機中のブラウザのページを破棄する

linux.cli.drawcursor = カーソルを描画

linux.cli.editsettings = 設定を編集する

linux.cli.enterapositiveinteger = 正の整数を入力してください。

linux.cli.enteryorn = { $literal1 }または{ $literal2 }を入力してください。

linux.cli.erroreditingsettingsx = 設定の編集中にエラーが発生しました: { $error }

linux.cli.errorx = エラー: { $error }

linux.cli.howmanyminutestopausefordefaultuntilyouresu = 一時停止する時間 (分単位、デフォルト: 再開するまで)

linux.cli.incompletesegments = { $count ->
   *[other] { $ws1 }未完了の区間{ $count }個
}

linux.cli.installgnomeandkwinactivityhelperassets = { $command1 }と{ $command2 }のアクティビティヘルパーのファイルをインストールする

linux.cli.installsystemduserservice = アカウントのsystemdサービスをインストールする

linux.cli.invaliddiscardreply = 破棄の応答が無効です

linux.cli.journalversionx = ジャーナルのバージョン: { $version-str }

linux.cli.linkedprivatestateisalreadyinuse = リンク済みの内部状態はすでに使用中です

linux.cli.missingexecutabledirectory = 実行ファイルのディレクトリがありません

linux.cli.moveexistingsolstonetmuxinto = 既存のsolstone for { $command0 }をこのアプリに移行する

linux.cli.nosessionbussothereisnodesktoptosetupx = セッションバスがないため、セットアップするデスクトップがありません: { $error }

linux.cli.notset = (未設定)

linux.cli.pairthisdevicewithyourjournal = このデバイスをジャーナルとペアリングする

linux.cli.pairthisdevicewithyourjournalexitcodes0pair = このデバイスをジャーナルとペアリングします。{ $ws1 }終了コード:{ $ws2 }0{ $ws3 }ペアリングと確認が完了、または確認済み{ $ws4 }1{ $ws5 }未ペアリング、変更なし、またはターミナルなし{ $ws6 }2{ $ws7 }使い方のエラー{ $ws8 }5{ $ws9 }保留中

linux.cli.pauseintake = 受け取りを一時停止する

linux.cli.resumeintake = 受け取りを再開する

linux.cli.screenaudiodesktopactivityoff = 画面、音声、デスクトップのアクティビティ: onまたはoff

linux.cli.segmentdurationinsecondsdefault300 = 区間の長さ (秒単位、デフォルト: 300)

linux.cli.segmentintervalseconds = 区間の長さ (秒)

linux.cli.servicex = { $ws1 }サービス: { $value1 }

linux.cli.settingsboolprompt = { $label } [{ $answer }]:{ $ws1 }

linux.cli.settingsintprompt = { $label } [{ $current }]:{ $ws1 }

linux.cli.settingssavedtox = { $ws1 }設定を{ $value1 }に保存しました

linux.cli.setupappalreadyrunning = solstoneアプリが実行中のため、セットアップを開始できませんでした。先にsolstoneアプリを停止して、もう一度お試しください。入力は使われていません。アプリの状態、構成、内部状態は変わっていません。

linux.cli.setupconfigfailed = solstoneアプリが構成を安全に更新できなかったため、ペアリングの前にセットアップに失敗しました。

linux.cli.setupconnectionfailed = セットアップに失敗しました: solstoneアプリはジャーナルに接続できませんでした。

linux.cli.setupfailedx = セットアップに失敗しました: { $error }

linux.cli.setupthegnomepaneliconwherepauseandresumel = 一時停止と再開を操作する{ $command1 }のパネルアイコンをセットアップする

linux.cli.showstatus = ステータスを表示する

linux.cli.showwhetherterminaliswhat = ターミナルがオンかどうかと、何をしているかを表示する

linux.cli.showyourappandjournalversions = アプリとジャーナルのバージョンを表示する

linux.cli.startatlogin = ログイン時にsolstoneアプリを起動: onまたはoff

linux.cli.startatloginnotinstalled = solstoneアプリは、このコンピューターで動かすためのセットアップがまだ済んでいません。{ $literal1 }を実行すると、今すぐ起動し、ログイン時にも起動します。

linux.cli.startpaused = 一時停止した状態で起動

linux.cli.startupcouldnotcontinuebecausethesolstoneapp = solstoneアプリが前回の実行の同期ステータスを消去できなかったため、起動を続けられませんでした。solstoneアプリがローカルデータを書き込めることを確認して、もう一度お試しください。

linux.cli.startupcouldnotcontinuebecausethesolstoneapp2 = solstoneアプリがローカルデータを安全に準備できなかったため、起動を続けられませんでした。solstoneアプリがローカルデータを書き込めることを確認して、もう一度お試しください。

linux.cli.streamnamedefaultstohostnamederived = ストリーム名 (デフォルト: ホスト名から作成)

linux.cli.streamx = ストリーム: { $stream }

linux.cli.terminaloffstatus = ターミナル: { $command3 }またはstatus

linux.cli.thesetakeeffectthenexttimethesolstoneappsta = これらの設定は、次にsolstoneアプリが起動したときに反映されます。

linux.cli.thesolstoneappforlinuxtakesinwhatyousharew = 共有したものをlinux用のsolstoneアプリが受け取り、そのすべてがジャーナルに入ります。solstoneの一部です。

linux.cli.turnterminal = ターミナルをオンにする

linux.cli.turnterminaloff = ターミナルをオフにする

linux.cli.uninstallsystemduserservice = アカウントのsystemdサービスをアンインストールする

linux.cli.verifyinstallprerequisites = インストールの前提条件を確認する

linux.cli.windowscopeexitedx = ウィンドウのスコープが終了しました: { $status }

linux.health.idleconfirmingwithyourjournal = 待機中、ジャーナルに確認中

linux.health.idleconnected = 待機中、接続済み

linux.health.idleconnecting = 待機中、接続中

linux.health.idleconnectionunavailableheldonthisdevice = 待機中、接続は利用できません（このデバイスに保存済み）

linux.health.idleconnectionunavailableheldonthisdevice2 = 待機中、接続は利用できません、このデバイスに保存済み

linux.health.idlenostatus = 待機中、ステータスなし

linux.health.idleofflineheldonthisdevice = 待機中、オフライン（このデバイスに保存済み）

linux.health.idleofflineheldonthisdevice2 = 待機中、オフライン、このデバイスに保存済み

linux.health.idlepairagain = 待機中、もう一度ペアリング

linux.health.idlepairingnotsaved = 待機中、ペアリングは未保存

linux.health.idlepairingrequired = 待機中、ペアリングが必要

linux.health.idlepairingunsafe = 待機中、ペアリングが安全ではありません

linux.health.idlesyncing = 待機中、同期中

linux.health.idlesyncuptodate = 待機中、同期は最新

linux.health.idleupdaterequired = 待機中、アップデートが必要

linux.health.journalmark = ジャーナル:{ $ws1 }{ $paired }

linux.health.markclaim = { $spoken }{ $ws1 }({ $claim })

linux.health.markclaimed = 自己申告、未検証

linux.health.n0pending = 保留中: 0件

linux.health.noidentitypresented = アイデンティティは提示されていません

linux.health.onconfirmingwithyourjournal = オン、ジャーナルに確認中

linux.health.onconnected = オン、接続済み

linux.health.onconnecting = オン、接続中

linux.health.onconnectionunavailableheldonthisdevice = オン、接続は利用できません（このデバイスに保存済み）

linux.health.onconnectionunavailableheldonthisdevice2 = オン、接続は利用できません、このデバイスに保存済み

linux.health.onnostatus = オン、ステータスなし

linux.health.onofflineheldonthisdevice = オン、オフライン（このデバイスに保存済み）

linux.health.onofflineheldonthisdevice2 = オン、オフライン、このデバイスに保存済み

linux.health.onpairagain = オン、もう一度ペアリング

linux.health.onpairingnotsaved = オン、ペアリングは未保存

linux.health.onpairingrequired = オン、ペアリングが必要

linux.health.onpairingunsafe = オン、ペアリングが安全ではありません

linux.health.onsyncing = オン、同期中

linux.health.onsyncuptodate = オン、同期は最新

linux.health.onupdaterequired = オン、アップデートが必要

linux.health.pendingunconfirmed = 保留中の件数は未確認

linux.health.sighting = { $header }:{ $ws1 }応答したもの:{ $ws2 }{ $answer }{ $ws3 }{ $paired }{ $footer }

linux.health.syncconfirmingwithyourjournal = 同期: ジャーナルに確認中

linux.health.syncconnecteduptodate = 同期: 接続済み、最新の状態です

linux.health.syncconnecting = 同期: 接続中

linux.health.syncconnectingwaitwhilethisdeviceconnectstoy = 同期: 接続中。このデバイスがジャーナルに接続するまでお待ちください

linux.health.syncconnectionunavailableheldonthisdevice = 同期: 接続は利用できません。このデバイスに保存してあります

linux.health.syncconnectionunavailableheldonthisdevicerest = 同期: 接続は利用できません。このデバイスに保存してあります。solstoneアプリを再起動してください。この状態が続く場合は、このデバイスをもう一度ペアリングしてください

linux.health.syncconnectionunavailablerestartthesolstoneapp = 同期: 接続は利用できません。solstoneアプリを再起動してください。この状態が続く場合は、このデバイスをもう一度ペアリングしてください

linux.health.synchealthconnectingwaitwhilethisdeviceconnec = 同期の状態: 接続中。このデバイスがジャーナルに接続するまでお待ちください

linux.health.synchealthconnectionunavailablerestartthesolst = 同期の状態: 接続は利用できません。solstoneアプリを再起動してください。この状態が続く場合は、このデバイスをもう一度ペアリングしてください

linux.health.synchealthofflineheldonthisdevicewillretry = 同期の状態: オフライン。このデバイスに保存してあります。再試行します

linux.health.synchealthpairingnotsavedfixthisdevicespair = 同期の状態: ペアリングは保存されていません。このデバイスのペアリングの権限を修正してから、solstoneアプリを再起動してください

linux.health.synchealthpairingunsaferepairthisdevicespair = 同期の状態: ペアリングが安全ではありません。このデバイスのペアリングを修復して、solstoneアプリを再起動してください

linux.health.synchealthpairthisdevicewithyourjournal = 同期の状態: このデバイスをジャーナルとペアリングしてください

linux.health.synchealthpairthisdevicewithyourjournalagain = 同期の状態: このデバイスをジャーナルともう一度ペアリングしてください

linux.health.synchealthupdaterequiredupdatethesolstoneapp = 同期の状態: アップデートが必要です。solstoneアプリをアップデートしてください

linux.health.synchealthwaiting = 同期のステータス: 接続済み、同期待ち

linux.health.synchealthwaitwhilethisdeviceconfirmswithyou = 同期の状態: このデバイスがジャーナルへの確認を終えるまでお待ちください

linux.health.synchealthyourjournalisreceivingnotconfirmed = 同期の状態: 同期中。ジャーナルではまだ確認されていません

linux.health.syncingfallback = 同期しています…

linux.health.syncnostatus = 同期: ステータスなし

linux.health.syncnostatusfromthesolstoneapprightnow = 同期: 現在、solstoneアプリからのステータスはありません

linux.health.syncnostatusthesolstoneappisnotrunningorha = 同期: ステータスなし。solstoneアプリが実行中ではないか、まだステータスがありません

linux.health.syncofflineheldonthisdevicewillretry = 同期: オフライン。このデバイスに保存してあります。再試行します

linux.health.syncofflinewillretry = 同期: オフライン。再試行します

linux.health.syncpairagain = 同期: もう一度ペアリング

linux.health.syncpairagainpairthisdevicewithyourjournala = 同期: もう一度ペアリングが必要です。このデバイスをジャーナルともう一度ペアリングしてください

linux.health.syncpairingnotsaved = 同期: ペアリングは未保存

linux.health.syncpairingnotsavedfixthisdevicespairingper = 同期: ペアリングは保存されていません。このデバイスのペアリングの権限を修正してから、solstoneアプリを再起動してください

linux.health.syncpairingrequired = 同期: ペアリングが必要

linux.health.syncpairingrequiredpairthisdevicewithyourjou = 同期: ペアリングが必要です。このデバイスをジャーナルとペアリングしてください

linux.health.syncpairingunsafe = 同期: ペアリングが安全ではありません

linux.health.syncpairingunsaferepairthisdevicespairingand = 同期: ペアリングが安全ではありません。このデバイスのペアリングを修復して、solstoneアプリを再起動してください

linux.health.syncpairthisdevicewithyourjournal = 同期: このデバイスをジャーナルとペアリングしてください

linux.health.syncpairthisdevicewithyourjournalagain = 同期: このデバイスをジャーナルともう一度ペアリングしてください

linux.health.syncprogress = 同期: { $progress }

linux.health.syncsyncingyourjournalisreceivingnotconfirmed = 同期: 同期中。ジャーナルではまだ確認されていません

linux.health.syncupdaterequiredupdatethesolstoneapp = 同期: アップデートが必要です。solstoneアプリをアップデートしてください

linux.health.syncupdatethesolstoneapp = 同期: solstoneアプリをアップデートしてください

linux.health.syncuptodate = 同期: 最新の状態です

linux.health.syncwaiting = 同期: 接続済み、同期待ち

linux.health.syncwaitwhilethisdeviceconfirmswithyourjourn = 同期: このデバイスがジャーナルへの確認を終えるまでお待ちください

linux.health.syncwaitwhilethisdeviceconnectstoyourjournal = 同期: このデバイスがジャーナルに接続するまでお待ちください

linux.health.thesolstoneappisnotrunningorhasnostatusyet = solstoneアプリが実行中ではないか、まだステータスがありません

linux.health.unknownjournalseenatx = { $address }で不明なジャーナルを検出しました

linux.health.unknownjournalseenthroughtherelay = リレー経由で不明なジャーナルを検出しました

linux.health.uptodateat = 同期の状態: { $timestamp }時点で最新の状態です

linux.health.waitingforyoutoconfirmyourjournalsmarknothi = ジャーナルのしるしの確認を待っています。確認するまで、待機中のものはジャーナルに入りません。{ $ws1 }準備ができたら、次を実行してください: { $literal2 }

linux.tray.aboutsolstone = solstoneについて

linux.tray.cachexmb = キャッシュ: { $value1 } MB

linux.tray.cantcheckwhichsessionisinfront = どのセッションが手前にあるかを確認できません

linux.tray.cantreachyourdesktop = デスクトップに接続できません

linux.tray.connectedallcaughtup = 接続済み · すべて最新です

linux.tray.connectedwaitingcount = { $count ->
   *[other] 接続済み · { $count }件待機中
}

linux.tray.connectedwaitingunconfirmed = 接続済み · 同期待ち

linux.tray.connecting = 接続しています…

linux.cli.automatic = 単独でインストールしたアプリの自動アップデートを確認または変更する

linux.cli.autoon = 自動アップデートはオンです。アプリは1日に1回確認します。オフにするには、ターミナルでsolstone-linux update --automatic offを実行してください。

linux.cli.autooff = 自動アップデートはオフです。オンにするには、ターミナルでsolstone-linux update --automatic onを実行してください。

linux.cli.autopaused = 2回失敗したため、自動アップデートを一時停止しました。毎日の確認を再開するには、ターミナルでsolstone-linux update --automatic onを実行してください。

linux.cli.autoinactive = 自動アップデートはオンですが、毎日の確認がスケジュールされていません。もう一度セットアップするには、ターミナルでsolstone-linux update --automatic onを実行してください。

linux.cli.autounavailable = このコマンドは、solstoneインストーラーがホームフォルダにアプリだけをセットアップした場合に使えます。ジャーナルも一緒にセットアップした場合は、solstone update --automatic statusを実行してください。

linux.cli.autofailed = アプリは自動アップデートの設定を確認できませんでした。デスクトップにログインして、solstone-linux update --automatic statusを実行してください。ヘルプが必要な場合は、support.solstone.appにアクセスしてください。

linux.tray.idlescreeninactive = 待機中（画面は使われていません）

linux.tray.n15minutes = 15分

linux.tray.n1hour = 1時間

linux.tray.n30minutes = 30分

linux.tray.notpaired = 未ペアリング

linux.tray.notrunning = 実行していません

linux.tray.offlinewaitingcount = { $count ->
   *[other] オフライン · { $count }件待機中
}

linux.tray.openjournal = ジャーナルを開く

linux.tray.opensettings = 設定を開く

linux.tray.pausedxmremaining = { $count ->
   *[other] 一時停止中（残り{ $count }分）
}

linux.tray.quitsolstone = solstoneを終了

linux.tray.resume = 再開

linux.tray.resumexmremaining = { $count ->
   *[other] 再開（残り{ $count }分）
}

linux.tray.screenintakecantstart = 画面の受け取りを開始できません

linux.tray.screenintakecouldntstart = 画面の受け取りを開始できませんでした

linux.tray.screenneedsattention = 画面の確認が必要です

linux.tray.screensharingnotallowed = 画面共有が許可されませんでした

linux.tray.tooltip = { $status }{ $break }{ $health }

linux.tray.untiliresume = 自分で再開するまで

linux.tray.waitingforscreenintake = 画面の受け取りが始まるのを待っています

linux.tray.waitingforyourdesktop = デスクトップを待っています

linux.tray.waitingnoneofyoursessionsisinfront = 待機中（自分のセッションはどれも手前にありません）

linux.tray.waitingyoursessionisntinfront = 待機中（自分のセッションが手前にありません）
