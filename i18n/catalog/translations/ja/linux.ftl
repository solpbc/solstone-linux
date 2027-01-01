linux.about.ageday = { $count ->
   *[other] { $formatted }日前
}

linux.about.agehour = { $count ->
   *[other] { $formatted }時間前
}

linux.about.ageminute = { $count ->
   *[other] { $formatted }分前
}

linux.about.app = linuxデスクトップアプリ

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = ジャーナル

linux.about.lastseen = { $journal } · 最後に確認: { $age }

linux.about.now = たった今

linux.about.unknown = ジャーナルのバージョン不明

linux.about.version = { $name } { $version }

linux.about.versionarch = { $name } { $version } · { $arch }

linux.about.versionbuild = { $name } { $version } ({ $build })

linux.about.versionbuildarch = { $name } { $version } ({ $build }) · { $arch }

linux.about.versionbuildos = { $name } { $version } ({ $build }) · { $os }

linux.about.versionbuildosarch = { $name } { $version } ({ $build }) · { $os } · { $arch }

linux.about.versionbuildosversion = { $name } { $version } ({ $build }) · { $os } { $osversion }

linux.about.versionbuildosversionarch = { $name } { $version } ({ $build }) · { $os } { $osversion } · { $arch }

linux.about.versionos = { $name } { $version } · { $os }

linux.about.versionosarch = { $name } { $version } · { $os } · { $arch }

linux.about.versionosversion = { $name } { $version } · { $os } { $osversion }

linux.about.versionosversionarch = { $name } { $version } · { $os } { $osversion } · { $arch }

linux.addmore.browseall = ジャーナルのすべてのインポート機能を見る

linux.addmore.browsealldesc = 日記アプリ、ブログ、AIチャット、メモ、からだのデータ

linux.addmore.checkingstatusnote = 状態を確認しています…

linux.addmore.choosefiles = このコンピューターのファイルを選択

linux.addmore.choosefilesdesc = PDF、音声、画像、またはアプリのエクスポート

linux.addmore.devicesunavailable = 現在、これらのソースを使っているほかのデバイスを読み込めません。

linux.addmore.empty = 「{ $query }」に一致するものはありません。

linux.addmore.guide = ガイド

linux.addmore.includesfamily = { $member }を含む

linux.addmore.loadingnote = ジャーナルを確認しています…

linux.addmore.localbrowsersdesc = ブラウザで許可したサイトのページ

linux.addmore.localclaudecodedesc = Claude Codeで入力した内容、その前の返答、各セッションの最後の返答

linux.addmore.localcodexdesc = Codexで入力した内容、その前の返答、各セッションの最後の返答

linux.addmore.localfoldersdesc = 選んだフォルダのメモ、書類、画像

linux.addmore.localobsidiandesc = ローカルの保管庫（Vault）にあるMarkdownのメモ

linux.addmore.localscreendesc = 画面と、デスクトップのアクティビティ

linux.addmore.localscreenshotsdesc = このコンピューターに保存されたスクリーンショット

linux.addmore.localterminaldesc = このコンピューターのtmuxセッション

linux.addmore.needsjournal = ジャーナルが必要です

linux.addmore.offlinenote = 現在、ジャーナルに接続できません。このコンピューターのソースとファイルのインポートは引き続き使えます。

linux.addmore.openfailed = 現在、ジャーナルを開けません。もう一度お試しください。

linux.addmore.openimports = ジャーナルでインポートを開く

linux.addmore.opensources = ジャーナルでソース画面を開く

linux.addmore.refusednote = ジャーナルがこのコンピューターを受け付けなくなりました。もう一度ペアリングすると、ジャーナルに接続するソース、アプリのインポート機能、ほかのデバイス向けのソースが表示されます。

linux.addmore.searcharia = ソース、アプリ、インポートを検索

linux.addmore.searchplaceholder = ソース、アプリ、エクスポートを検索

linux.addmore.sectionimports = ファイルまたは別のアプリからインポート

linux.addmore.sectionlocal = このコンピューター上

linux.addmore.sectionlocalactive = すでに使用中

linux.addmore.sectionotherdevices = ほかのデバイスで利用できるもの

linux.addmore.sectionsyncs = ジャーナルに接続

linux.addmore.servicedownnote = solstoneアプリは現在、実行されていないか、応答していません。

linux.addmore.setup = セットアップ

linux.addmore.unpairednote = ジャーナルを接続すると、ジャーナルに接続するソース、アプリのインポート機能、ほかのデバイス向けのソースが表示されます。

linux.addmore.unsupportednote = ここでジャーナルのソースとインポート機能を見るには、ジャーナルをアップデートしてください。

linux.addmore.usedon = 使用中: { $devices }

linux.agents.automationwarning = 自分で入力するセッションにだけ使ってください。ここで別のツールが{ $agent }を動かしたりラップしたりしている場合は、使わないでください。自動の入力は、自分の入力と同じに見えるためです。

linux.agents.checking = セッションを確認しています…

linux.agents.checkingdetail = { $agent }のセッションを確認しています…

linux.agents.choicehelper = 「オンのままにする」では、既存の履歴がジャーナルに入り、新しいセッションのためにソースはオンのままになります。「1回だけインポート」では、既存の履歴を1回取り込み、ソースはオフのままです。

linux.agents.claudecodebreath = solstoneアプリは、Claude Codeで入力した内容をその前の返答と一緒に受け取り、セッションで30分間やり取りがないと、そのセッションの最後の返答も受け取ります。そのすべてがジャーナルに入ります。ツールの出力と、非対話型またはSDKのセッションは含めません。Claude Codeに残っている会話履歴より古いプロンプトは、返答なしで届きます。

linux.agents.cli.about = Claude CodeとCodexのセッションのソースを管理する

linux.agents.cli.busyline = { $agent }のセッションを処理しています…

linux.agents.cli.helpwarning = 自分で入力するセッションにだけ使ってください。ここで別のツールがClaude CodeまたはCodexを動かしたりラップしたりしている場合は、使わないでください。自動の入力は、自分の入力と同じに見えるためです。

linux.agents.cli.nonefound = いつもの場所に、Claude CodeとCodexのセッションログはどちらも見つかりませんでした。

linux.agents.cli.notdetected = いつもの場所に{ $agent }のセッションログが見つかりませんでした。

linux.agents.cli.offabout = コーディングエージェントのソースをオフにする

linux.agents.cli.onabout = コーディングエージェントのソースをオンにする (既存の履歴も含む)

linux.agents.cli.onceabout = ソースをオンにせずに、既存の履歴を1回だけインポートする

linux.agents.cli.oncestarted = { $agent }の履歴を1回だけインポートしています。完了しても、{ $agent }はオフのままです。

linux.agents.cli.statusabout = 検出されたコーディングエージェントのソースと、そのステータスを表示する

linux.agents.cli.statusline = { $agent }: { $state }

linux.agents.cli.turnedoff = { $agent }はオフです。すでにジャーナルにあるものは残ります。

linux.agents.cli.turnedon = { $agent }はオンです。既存の履歴も含まれます。

linux.agents.cli.warning = 注: 自分で入力するセッションにだけ使ってください。ここで別のツールが{ $agent }を動かしたりラップしたりしている場合は、使わないでください。自動の入力は、自分の入力と同じに見えるためです。

linux.agents.codexbreath = solstoneアプリは、Codexで入力した内容をその前の返答と一緒に受け取り、セッションで30分間やり取りがないと、そのセッションの最後の返答も受け取ります。そのすべてがジャーナルに入ります。ツールの出力と、非対話型またはSDKのセッションは含めません。

linux.agents.importing = 履歴をインポートしています…

linux.agents.importingdetail = { $agent }の履歴をインポートしています…

linux.agents.importonce = 1回だけインポート

linux.agents.keepon = オンのままにする

linux.agents.paused = solstoneアプリが一時停止中の間、一時停止しています。

linux.agents.staysinjournal = オフにしても、すでにジャーナルにあるものは残ります。

linux.agents.trouble = { $agent }のセッションで問題が発生しました。{ $agent }のセッションログを読み取れること、ジャーナルに接続できて最新の状態であることを確認して、もう一度お試しください。

linux.agents.troublesub = 完了できませんでした

linux.agents.turnoff = オフにする

linux.agents.waiting = { $count ->
   *[other] { $display }件が同期待ち
}

linux.bin.solstoneterminal.couldnotinstallsiginthandler = { $literal1 }ハンドラーを設定できませんでした: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = { $literal1 }ハンドラーを設定できませんでした: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: 実行ファイルは絶対パスである必要があります

linux.bin.solstoneterminal.nothinghere = { $value1 }: ここには何もありません

linux.bin.solstoneterminal.stillrunning = { $value1 }: まだ実行中です

linux.browser.status.browserconnected = ブラウザ: { $value1 }が接続済み

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }このコンピューターで、ブラウザのページ{ $value1 }分がジャーナルに入るのを待っています

linux.browser.status.chromeedge = ChromeまたはEdge

linux.browser.status.ifyouhaventyet = { $ws1 }まだの場合は、{ $served }にsolstoneの拡張機能を追加してください: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.clipboard.agentinstructions = linux用のsolstoneアプリ (リポジトリ: { $repo })
    ソースコード: { $repository }
    セットアップとアーキテクチャについては、INSTALL.mdを読んでください: { $install }
    構成: { $config_path }
    区間: { $captures_dir }
    ログ: { $logs }
    サービス: { $service }

linux.control.screenandaudioneedyourdesktopsession = 画面と音声: デスクトップセッションが必要ですが、実行中のものがありません

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }solstone for { $literal2 }は停止されていたため、ターミナルはオフのままです

linux.control.terminalhistorycontinued = { $ws1 }ターミナルの履歴: 継続しています

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }ターミナルの履歴: 以前のペアリングのまま継続しています

linux.control.thesolstoneappdidnotanswerin = solstoneアプリから時間内に応答がありませんでした。しばらくしてから、もう一度お試しください。

linux.control.thesolstoneappisntrunning = { $ws1 }solstoneアプリは実行されていません

linux.control.thesolstoneappisntrunningstart = solstoneアプリは実行されていません。起動してから、もう一度お試しください。

linux.control.thesolstoneappisstartingtryagain = solstoneアプリは起動中です。しばらくしてから、もう一度お試しください

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }確認が必要です: サポートにお問い合わせください

linux.copy.aboutheading = solstoneについて

linux.copy.aboutmadeby = 提供: { $literal1 }

linux.copy.activityonly = アクティビティのみ

linux.copy.activityroute = アクティビティの経路

linux.copy.anythingwaitingsyncstaysthis = 同期待ちのものは、このコンピューターに残ります。対処方法を確認するには、次を実行してください: { $literal1 }

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = 同期待ちのものは、このコンピューターに残ります。ジャーナルに接続できるようになったら、solstoneアプリがもう一度試します。

linux.copy.appsleftoutofdesktopactivity = デスクトップのアクティビティから除外するアプリ

linux.copy.appversion = アプリのバージョン

linux.copy.attentioncount = { $count ->
   *[other] { $formatted }件の確認が必要です
}

linux.copy.audio = 音声

linux.copy.audiointakecancontinue = 音声の受け取りは続けられます。

linux.copy.availablelogsareshownbelowcheckthenotesforg = 利用できるログを下に表示しています。コピーを保存する前に、注記で抜けがないか確認してください。

linux.copy.cancelpairing = ペアリングをキャンセル

linux.copy.checkingstatus = 状態を確認しています…

linux.copy.checkstatus = 状態を確認

linux.copy.choose = 選択

linux.copy.choosefolder = フォルダを選択

linux.copy.choosefolder.v4cba918b = フォルダを選択…

linux.copy.chooseobsidianvault = { $literal1 }の保管庫（Vault）を選択

linux.copy.configfile = 構成ファイル

linux.copy.confirming = 確認しています…

linux.copy.confirmyourjournalsmark = ジャーナルのしるしを確認

linux.copy.connected = 接続先

linux.copy.connecting = 接続しています…

linux.copy.connectjournal = ジャーナルに接続

linux.copy.copysaved = コピーを保存しました。

linux.copy.couldntcheckwhetherallyoursettingsweresaved = すべての設定が保存されたかどうかを確認できませんでした。もう一度試す前に、設定を読み込み直してください。

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = 受け取りが一時停止したかどうかを確認できませんでした。もう一度試す前に、状態を確認してください。

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = 受け取りが再開したかどうかを確認できませんでした。もう一度試す前に、状態を確認してください。

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = ペアリングが完了したかどうかを確認できませんでした。もう一度試す前に、状態を確認してください。

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = そのリンクを開けませんでした。{ $literal1 }にアクセスするか、{ $literal2 }にメールを送ってください。

linux.copy.couldntopenthesolstonewindow = solstoneのウィンドウを開けませんでした

linux.copy.couldntopenthesolstonewindowopenxfordetails = solstoneのウィンドウを開けませんでした。詳細を見るには、{ $path }を開いてください。

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = ブラウザを開けませんでした。もう一度試すか、いつものアドレスからジャーナルを開いてください。

linux.copy.couldntpauseintaketryagain = 受け取りを一時停止できませんでした。もう一度お試しください。

linux.copy.couldntreadthelogfilestryagain = ログファイルを読み取れませんでした。もう一度お試しください。

linux.copy.couldntreadthelogstryagain = ログを読み取れませんでした。もう一度お試しください。

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = solstoneアプリの状態を読み取れませんでした。実行中かどうかを確認して、もう一度お試しください。

linux.copy.couldntreadyoursettingstryagainbeforemaking = 設定を読み取れませんでした。変更を加える前に、もう一度お試しください。

linux.copy.couldntrestartthesolstoneappcheckthedetails = solstoneアプリを再起動できませんでした。詳細を確認して、もう一度お試しください。

linux.copy.couldntresumeintaketryagain = 受け取りを再開できませんでした。もう一度お試しください。

linux.copy.couldntsaveactivityintaketryagain = アクティビティの受け取りの設定を保存できませんでした。もう一度お試しください。

linux.copy.couldntsaveallyoursettingsyoureditsarestill = 一部の設定を保存できませんでした。編集した内容はここに残っています。もう一度お試しください。

linux.copy.couldntsavethecopytrysavingtoanotherfolder = コピーを保存できませんでした。別のフォルダに保存してみてください。

linux.copy.couldntsaveyouranswertryagain = 回答を保存できませんでした。もう一度お試しください。

linux.copy.couldntsaveyoursettingscheckthedetailsthent = 設定を保存できませんでした。詳細を確認して、もう一度お試しください。

linux.copy.couldntstartthesolstoneappcheckthedetailsth = solstoneアプリを起動できませんでした。詳細を確認して、もう一度お試しください。

linux.copy.couldntverify = 確認できませんでした

linux.copy.couldntverifyjournalso = ジャーナルを確認できなかったため、何も接続していません。もう一度試すか、ペアリングリンクを貼り付けてください。

linux.copy.couldntworkoutthismarksotheresnothingtoco = このしるしを割り出せなかったため、見比べるものがありません。現在のペアリングは引き続き使われます。

linux.copy.couldntworkoutyourjournalsmarksotheresnot = そのジャーナルのしるしを割り出せなかったため、見比べるものがありません。ジャーナルから新しいペアリングリンクを取得して、もう一度お試しください。

linux.copy.countwaitingsync = { $count }件が同期待ち

linux.copy.d1 = オンの間、solstoneアプリはこのコンピューターで撮ったスクリーンショットを受け取り、ジャーナルは1枚ずつ、撮った時刻（分）のところに残します。

linux.copy.d10 = スクリーンショットツールの中には、指示したときにだけ保存するものがあります。保存していないスクリーンショットは入りません。

linux.copy.d15 = これについて詳しく

linux.copy.d8 = このコンピューターに「スクリーンショット」フォルダが見つかりませんでした。スクリーンショットの保存先のフォルダを選択してください。

linux.copy.d8pickertitle = スクリーンショットの保存先のフォルダを選択

linux.copy.desktopactivity = デスクトップのアクティビティ

linux.copy.desktopactivityisonwheneverthesolstoneapptak = デスクトップのアクティビティは、solstoneアプリが画面を受け取っている間はいつもオンで、一時停止すると両方が一時停止します。共有したアプリ、ウィンドウのタイトル、ウェブアドレス、操作中または操作なしの時間をsolstoneアプリが受け取り、そのすべてがジャーナルに入ります。

linux.copy.doesthismatchyourjournal = ジャーナルと一致していますか？

linux.copy.drawcursor = カーソルを描画

linux.copy.enterawholenumbergreaterthan0 = 0より大きい整数を入力してください。

linux.copy.foundjournalthiscomputer = このコンピューターでジャーナルが見つかりました

linux.copy.from = { $folder }から

linux.copy.getafreshlink = 新しいリンクを取得

linux.copy.gethelp = ヘルプを見る

linux.copy.healthdetails = 状態の詳細

linux.copy.heldinvitechecking = 確認しています…

linux.copy.heldinvitediscard = 招待を破棄

linux.copy.heldinviteneedsupdatebody = この招待には、共有に対応した新しいバージョンのジャーナルが必要です。招待はこのデバイスに保存されたままなので、送り直してもらう必要はありません。ジャーナルをアップデートしたら、もう一度お試しください。

linux.copy.heldinviteneedsupdatetitle = ジャーナルはまだこの招待を開けません

linux.copy.heldinvitenotreadybody = ジャーナルはまだセットアップ中か復元中です。招待はこのデバイスに保存されたままなので、送り直してもらう必要はありません。ジャーナルで完了してから、もう一度お試しください。

linux.copy.heldinvitenotreadytitle = ジャーナルの準備がまだできていません

linux.copy.heldinvitestillneedsupdate = たった今確認しました。ジャーナルはまだこの招待を開けません。

linux.copy.heldinvitestillnotready = たった今確認しました。ジャーナルはまだセットアップ中か復元中です。

linux.copy.heldinviteunreachable = 現在、ジャーナルを確認できません。招待は引き続きこのデバイスに保存されています。しばらくしてから、もう一度お試しください。

linux.copy.help = ヘルプ

linux.copy.helpreport = 問題を報告

linux.copy.intake = 受け取り

linux.copy.intakeisntrunning = 受け取りは動作していません。

linux.copy.intakeispauseduntilyouresume = 再開するまで、受け取りは一時停止中です。

linux.copy.intakeisrunning = 受け取りは動作中です。

linux.copy.journal = ジャーナル

linux.copy.journal3 = ジャーナル

linux.copy.journaldetails = ジャーナルの詳細

linux.copy.journallinkinvalidbody = チャットからリンク全体をコピーして、もう一度開いてください。

linux.copy.journallinkinvalidtitle = このジャーナルのリンクは無効です。

linux.copy.journalneedsupdatebeforeit = ジャーナルがこれらのメモを受け取るには、アップデートが必要です。メモはこのコンピューターで待機しています。

linux.copy.journalsetupaction = このコンピューターにジャーナルをセットアップ

linux.copy.journalsetupfailed = ジャーナルを準備できませんでした。確認が必要なことを見るには、ターミナルで{ $literal1 }を実行してください。

linux.copy.journalsetupinbrowser = ブラウザでセットアップを完了してください。

linux.copy.journalsetupinstall = ジャーナルをインストール

linux.copy.journalsetupnotinstalled = このコンピューターには、まだジャーナルがインストールされていません。

linux.copy.journalsetupopenfailed = ジャーナルの準備はできましたが、ブラウザが開きませんでした。セットアップを完了するには、ターミナルで{ $literal1 }を実行してください。

linux.copy.journalsetuppreparing = ジャーナルを準備しています…

linux.copy.keepdesktopactivityonwhilepaused = 一時停止中もデスクトップのアクティビティをオンのままにする

linux.copy.lastchecked = 最終確認

linux.copy.lastdelivery = 最後の受け渡し

linux.copy.lastdeliveryvalue = 最後の受け渡し: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = linuxはプライベートウィンドウを判別しません。

linux.copy.mark = しるし

linux.copy.markunavailable = しるしは利用できません

linux.copy.markunavailablesecond = 利用できません

linux.copy.moveit = 移行

linux.copy.movesolstonetmux = solstone for { $literal1 }を移行しますか？

linux.copy.needahandreachahumanwerehappytohelp = お困りですか？ お問い合わせください。喜んでお手伝いします。

linux.copy.needattention = 要確認

linux.copy.needsattention = 確認が必要です

linux.copy.newpairingcancelled = 新しいペアリングをキャンセルしました

linux.copy.newpairingcancelledyourcurrentpairingstaysin = 新しいペアリングをキャンセルしました。現在のペアリングは引き続き使われます。

linux.copy.nologfilesareavailableyettryagainafterusing = 利用できるログファイルはまだありません。アプリを使ったあとで、もう一度お試しください。

linux.copy.norecentlogsareavailableyettryagainafterusi = 利用できる最近のログはまだありません。アプリを使ったあとで、もう一度お試しください。

linux.copy.notpresented = 未 · 提示

linux.copy.notesprogress = { $count ->
       *[other] { $found }件中{ $sent }件のメモがジャーナルにあります
    }

linux.copy.nothingthiscomputerhaskept = このコンピューターに残していたものは、このリンク経由でそのジャーナルに送られていません。間違ったリンクを貼り付けたか、何か問題がある可能性があります。ジャーナルから新しいペアリングリンクを取得してもう一度試すか、{ $literal1 }にメールで連絡してください。お手伝いします。

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = 確認するまで、待機中のものはジャーナルに入りません。

linux.copy.noticealerts = このコンピューターの通知

linux.copy.noticealertsoff = オフです。デスクトップセッションを通じてデスクトップのバナーを受け取るには、オンにしてください。

linux.copy.noticealertson = オンです。新しい通知はデスクトップのバナーで表示されます。

linux.copy.noticeapionly = ジャーナルの通知履歴は、まだ準備ができていません。ここで開くには、ジャーナルをアップデートしてください。

linux.copy.noticedenied = このコンピューターでは通知履歴を開けません。

linux.copy.noticeheadless = デスクトップのないコマンドラインのインストールでは、バナーは表示されません。代わりに、ジャーナルで通知履歴を開いてください。

linux.copy.noticehistory = 通知履歴

linux.copy.noticehistorybody = ジャーナルに保存された通知を開きます。

linux.copy.noticehistoryopen = 通知履歴を開く

linux.copy.noticelocked = ジャーナルのロックを解除してから、もう一度通知履歴を開いてください。

linux.copy.noticeportal = linuxのデスクトップの中には、バナーをクリックしてもアプリが開かないものがあります。クリックしても何も起こらない場合は、ここで通知履歴を開いてください。

linux.copy.noticesection = 通知

linux.copy.noticeunavailable = このセッションでは、デスクトップの通知サービスから応答がありませんでした。通知履歴は、引き続きここで使えます。

linux.copy.noticeunsupported = ジャーナルには、まだ通知履歴がありません。

linux.copy.notpaired = 未ペアリング

linux.copy.notreachingyourjournalrightnow = 現在ジャーナルに接続できません

linux.copy.notthisdevice = このデバイスにないもの

linux.copy.notyet = まだありません

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = ジャーナルには、別のデバイスの「{ $vault }」という名前の保管庫（Vault）がすでにあります。続けると、両方のデバイスの変更がジャーナルに入ります。

linux.copy.obsidianwarningdate = ジャーナルには、別のデバイスの「{ $vault }」という名前の保管庫（Vault）がすでにあり、最終更新は{ $date }です。続けると、両方のデバイスの変更がジャーナルに入ります。

linux.copy.obsidianwarningdevice = ジャーナルには、{ $device }の「{ $vault }」という名前の保管庫（Vault）がすでにあります。続けると、両方のデバイスの変更がジャーナルに入ります。

linux.copy.obsidianwarningdevicedate = ジャーナルには、{ $device }の「{ $vault }」という名前の保管庫（Vault）がすでにあり、最終更新は{ $date }です。続けると、両方のデバイスの変更がジャーナルに入ります。

linux.copy.off = オフ

linux.copy.offmeansnonethreegoes = オフにすると、デスクトップで何をしていても、3つのどれもジャーナルに入りません。

linux.copy.ofinyourjournal = { $total }枚中{ $done }枚がジャーナルにあります

linux.copy.omittedbytes = { $count ->
   *[other] { $break }[{ $formatted }バイトを省略]{ $break }
}

linux.copy.on = オン

linux.copy.openthenetworkappinyourjournalandgetapairi = ジャーナルでネットワーク画面を開いて、ペアリングリンクを取得してください。

linux.copy.openyourjournal = ジャーナルを開く

linux.copy.otherfilesinstaywheretheyare = { $folder }内のほかのファイルは、今の場所に残ります。

linux.copy.pairadevice = デバイスをペアリング

linux.copy.pairagain = もう一度ペアリング

linux.copy.pairing = ペアリングしています…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = ペアリングをキャンセルしました。準備ができたら、ジャーナルから新しいペアリングリンクを取得してください。

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = ペアリングできませんでした。ジャーナルから新しいペアリングリンクを取得して、もう一度お試しください。

linux.copy.pairinglink = ペアリングリンク

linux.copy.partthisvaultcant = この保管庫（Vault）の一部を読み取れません。中にあるフォルダの権限を確認してください。保管庫（Vault）の残りの部分は、引き続きジャーナルに入ります。

linux.copy.pasteapairinglinkfromyourjournal = ジャーナルのペアリングリンクを貼り付けてください。

linux.copy.pastepairinglink = ペアリングリンクを貼り付け

linux.copy.pause = 一時停止

linux.copy.paused = 一時停止中

linux.copy.pausing = 一時停止しています…

linux.copy.quit = solstoneを終了

linux.copy.quitfailed = solstoneアプリを停止できませんでした。もう一度お試しください。

linux.copy.readinglogs = ログを読み込んでいます…

linux.copy.readrecentlogs = 最近のログを読む

linux.copy.readsettingsagain = 設定を読み込み直す

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = 下のログを読んでから、コピーを保存するかどうかを選んでください。

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = サポートへの報告用にコピーを保存する前に、solstoneアプリの最近のログを読んでください。ここからは何も送信されません。

linux.copy.recentlogs = 最近のログ

linux.copy.restarting = 再起動しています…

linux.copy.restartneeded = 再起動が必要です

linux.copy.restartthesolstoneapp = solstoneアプリを再起動

linux.copy.resume = 再開

linux.copy.resuming = 再開しています…

linux.copy.s1 = スクリーンショット

linux.copy.s10counting = 確認しています…

linux.copy.s10today = 今日から始める

linux.copy.s11 = どこまでさかのぼるかを選んでから取り込みます。

linux.copy.s12 = スクリーンショットの枚数を数えられませんでした。

linux.copy.s14 = すでにジャーナルにあるスクリーンショットは、フォルダから削除してもジャーナルに残ります。

linux.copy.s15 = すでにジャーナルにあるものは、一時停止してもオフにしても残ります。

linux.copy.s16computer = 一時停止中に撮ったスクリーンショットは入りません。

linux.copy.s17 = すでにジャーナルにあるスクリーンショットが、もう一度取り込まれることはありません。

linux.copy.s19 = ジャーナルに入るのを待っています

linux.copy.s21 = ジャーナルのアップデートを待っています。スクリーンショットはこのコンピューターで待機します。

linux.copy.s22 = フォルダ

linux.copy.s23 = solstoneアプリがスクリーンショットだと判別できるものだけが入ります。

linux.copy.s7 = 今日より前の分

linux.copy.s9 = 取り込む前に、スクリーンショットが何枚あるかを確認できます。

linux.copy.saveacopy = コピーを保存…

linux.copy.savesettings = 設定を保存

linux.copy.saving = 保存しています…

linux.copy.savingcopy = コピーを保存しています…

linux.copy.savingwritesexactlythepreviewabove = 保存すると、上のプレビューがそのまま書き込まれます。

linux.copy.screen = 画面

linux.copy.screenandaudioarepauseduntilyouresumedesktop = 再開するまで、画面と音声は一時停止中です。デスクトップのアクティビティは続きます。

linux.copy.screenandaudiostillpausedesktopactivitykeeps = これをオンにすると、一時停止で画面と音声は止まりますが、デスクトップのアクティビティはオンのままです。

linux.copy.screenaudiodesktopactivity = 画面、音声、デスクトップのアクティビティ

linux.copy.screenintakeiswaiting = 画面の受け取りは待機中です

linux.copy.screenshotslookback76 = 過去30日間

linux.copy.screenshotslookback77 = 過去6か月間

linux.copy.screenshotslookback78 = 過去1年間

linux.copy.screenshotslookback79 = すべて

linux.copy.screenshotslookback80 = 今日より前はなし

linux.copy.screenshotsprogress = { $count ->
       *[other] スクリーンショット{ $total }枚中{ $done }枚がジャーナルにあります
    }

linux.copy.seconds = 秒

linux.copy.segmentinterval = 区間の長さ

linux.copy.settings = 設定

linux.copy.settingsactivityonlyhelp = デスクトップのアクティビティのみで、画面と音はオフです。

linux.copy.settingssaved = 設定を保存しました。

linux.copy.solstoneappcantread = solstoneアプリはこの保管庫（Vault）を読み取れません。フォルダがあることと、フォルダのあるドライブが接続されていることを確認してください。接続できない間、ジャーナルの内容は何も変わりません。

linux.copy.solstoneappcouldntsave = solstoneアプリは、この保管庫（Vault）をどこまで読み取ったかを保存できませんでした。このコンピューターに空き容量があることを確認してください。

linux.copy.solstoneappdidntfind = solstoneアプリは、このコンピューターで保管庫（Vault）を見つけられませんでした。代わりにフォルダを選択してください。

linux.copy.solstoneapptakesnotesone = solstoneアプリは、このコンピューターにある1つの保管庫（Vault）のメモを受け取ります。まずすべてのメモがジャーナルに入り、その後は変更されるたびに1件ずつ入ります。保管庫（Vault）はそのまま残ります。

linux.copy.somenotescouldntgo = 一部のメモをジャーナルに入れられませんでした。solstoneアプリは、次に起動したときにもう一度試します。

linux.copy.somethingansweredinsteadjournal = ジャーナルの代わりに別のものが応答しました

linux.copy.somethingansweredthiscomputerat = { $address }で何かがこのコンピューターに応答しましたが、このコンピューターとペアリングされているジャーナルではありません。現在そのアドレスを使っている別のデバイスか、アイデンティティがリセットされた場合は自分のジャーナルの可能性があります。「応答したもの」の下にあるしるしが、現在ジャーナルに表示されているしるしと一致する場合は、このコンピューターをもう一度ペアリングしてください。

linux.copy.somethingansweredthiscomputerthrough = リレー経由で何かがこのコンピューターに応答しましたが、このコンピューターとペアリングされているジャーナルではありません。直接の接続に比べると、確実ではありません。

linux.copy.starting = 起動しています…

linux.copy.startpaused = 一時停止した状態で起動

linux.copy.startthesolstoneapp = solstoneアプリを起動

linux.copy.statusunavailable = 状態を確認できません

linux.copy.syncingjournal = ジャーナルに同期しています…

linux.copy.takestmuxsessionsallit = { $literal1 }のセッションを受け取り、そのすべてがジャーナルに入ります。このコンピューターに{ $literal1 }が必要です。{ $literal2 }経由でも、デスクトップがなくても使えます。

linux.copy.terminal = ターミナル

linux.copy.thatdoesntmatch = 一致しません

linux.copy.thatfolderisntobsidian = そのフォルダは{ $literal1 }の保管庫（Vault）ではないため、solstoneアプリは追加しませんでした。保管庫（Vault）自体のフォルダを選択してください。

linux.copy.thatfoldersnamecan = そのフォルダの名前は、ジャーナルで保管庫（Vault）の名前として使えません。フォルダの名前を変更して、もう一度お試しください。

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = そのペアリングリンクは、solstoneアプリが読み取れるものではありません。ジャーナルから新しいペアリングリンクを取得して、もう一度お試しください。

linux.copy.thefolderisntonthiscomputer = { $folder }フォルダは、もうこのコンピューターにありません。

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[ログのプレビューは制限されています。ほかにもログのテキストがある可能性があります]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = しるしを確認している間に、ペアリングが変わりました。確定する前に、現在のしるしを確認してください。

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = ペアリングの受付時間が終わりました。ジャーナルから新しいペアリングリンクを取得して、もう一度お試しください。

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = 「アクティビティのみ」の変更は、次にsolstoneアプリを起動したときに有効になります。

linux.copy.thesolstoneappcannowconnecttoyourjournal = solstoneアプリがジャーナルに接続できるようになりました。

linux.copy.thesolstoneapphasntansweredyetcheckforades = solstoneアプリからまだ応答がありません。デスクトップに共有の確認が表示されていないかを見てから、状態を確認してください。

linux.copy.thesolstoneapprestartedwithyoursavedsettings = solstoneアプリは、保存した設定で再起動しました。

linux.copy.thewindowcouldntstartopenxfordetails = ウィンドウを起動できませんでした。詳細を見るには、{ $path }を開いてください。

linux.copy.thewindowcouldntstarttryopeningitagain = ウィンドウを起動できませんでした。もう一度開いてみてください。

linux.copy.thewindowneedsgtk46ornewercouldntloadits = ウィンドウには{ $literal1 } 4.6以降が必要です。デスクトップのライブラリを読み込めませんでした。詳細を見るには、{ $path }を開いてください。

linux.copy.thisisjournal = これが自分のジャーナルです

linux.copy.thismovessolstonetmuxinto = solstone for { $literal1 }をこのアプリに移行します。移行元は停止し、この先ずっと動きません。移行元で待機中のものは、このアプリを通じてジャーナルに入り、入れられないものはこのコンピューターに残ります。このアプリがまだペアリングされていない場合は、solstone for { $literal1 }が使っているジャーナルとペアリングします。

linux.copy.thisstartsthesolstoneappnow = solstoneアプリを今すぐ起動します。このウィンドウを開くだけでは、受け取りは始まりません。

linux.copy.thisstartsthesolstoneappnowandatsigninopen = solstoneアプリを今すぐ起動し、ログイン時にも起動します。このウィンドウを開くだけでは、受け取りは始まりません。

linux.copy.toolargebring = 大きすぎて取り込めません

linux.copy.tryagain = 再試行

linux.copy.turningthisoffstopsbringing = オフにすると、変更は取り込まれなくなります。すでにジャーナルにあるものはジャーナルに残り、待機中のものは、もう一度オンにするまでこのコンピューターに残ります。

linux.copy.turnoff = オフにする

linux.copy.unavailable = 利用できません

linux.copy.updateshow = 自動アップデートがオンのとき、solstoneインストーラーがこのコンピューターにアプリとジャーナルの両方をセットアップしていれば、アプリはジャーナルと一緒にアップデートされます。そうでない場合は、solstoneインストーラーに--upgradeを付けて、もう一度実行してください。

linux.copy.updatesjournalversion = ジャーナルのバージョン

linux.copy.usethisvault = この保管庫（Vault）を使う

linux.copy.vault = 保管庫（Vault）

linux.copy.vaultsthiscomputer = このコンピューターの保管庫（Vault）

linux.copy.vaultwiththisnameis = この名前の保管庫（Vault）は、すでにジャーナルにあります

linux.copy.versionvalue = アプリのバージョン: { $value }

linux.copy.viewdetails = 詳細を表示

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = solstoneアプリの応答を待っています。デスクトップで何を共有するかを尋ねられたら、そこで選んでください。

linux.copy.waitingforyoutoconfirmyourjournalsmark = ジャーナルのしるしの確認を待っています

linux.copy.waitingjournalupdate = ジャーナルのアップデートを待っています

linux.copy.waitingreachjournal = ジャーナルへの接続を待っています

linux.copy.waitingtosync = 同期待ち

linux.copy.waitingvalue = 同期待ち: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = ウェブアドレス（デスクトップのアクセシビリティがオンになります）

linux.copy.whatanswered = 応答したもの

linux.copy.windowtitles = ウィンドウのタイトル

linux.copy.windowtitlesleftoutofdesktopactivity = デスクトップのアクティビティから除外するウィンドウのタイトル

linux.copy.yesthisismyjournal = はい、自分のジャーナルです

linux.copy.your = 自分の

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = このしるしを確認するまで、現在のペアリングが引き続き使われます。

linux.copy.yourjournalnotsetupyet = ジャーナル、まだセットアップされていません

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = ジャーナルのしるしは確認済みですが、solstoneアプリを再起動できませんでした。もう一度お試しください。

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = ジャーナルのしるしは確認済みですが、solstoneアプリの確認が必要です。詳細を見て、もう一度お試しください。

linux.copy.yourjournalsmarkunavailablerightnow = ジャーナルのしるし、現在は利用できません

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = 設定は保存されていますが、solstoneアプリを再起動できませんでした。もう一度お試しください。

linux.copy.yoursettingsaresavedrestartthesolstoneappto = 設定は保存されています。すぐに使うには、solstoneアプリを再起動してください。

linux.copy.yoursettingschangedoutsidethiswindowreadthem = 設定がこのウィンドウの外で変更されました。保存する前に、設定を読み込み直してください。

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = このしるしはジャーナルに表示されているものと一致しないと答えました。現在のペアリングは引き続き使われます。ジャーナルから新しいペアリングリンクを取得するか、{ $literal1 }にメールで連絡してください。お手伝いします。

linux.desktop.anothercopyisalreadyrunning = solstoneアプリの別のコピーがすでに実行中です ({ $busname }を保持しています)。そのため、このコピーは起動しませんでした。状態を確認するには、次を実行してください: { $statuscommand }

linux.desktop.clipboardcommandexitedunsuccessfully = クリップボードのコマンドが正常に終了しませんでした

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = ジャーナルを開けませんでした。solstoneアプリが再接続するのを待ってから、もう一度お試しください。

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = コピーできませんでした。バージョンを選択してコピーするには、`{ $literal1 } about`を実行してください。

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = { $value1 }がないため、コピーできませんでした。インストールするか、`{ $literal1 } about`を実行して、バージョンを選択してコピーしてください。

linux.desktop.observercommandmustberoutedbytherunloopowne = observerコマンドは、実行ループの所有元が振り分ける必要があります

linux.doctor.cantreachyourdesktopxlogoutandbackintore = デスクトップに接続できません ({ $value1 })。元に戻すには、ログアウトしてもう一度ログインしてください

linux.doctor.couldnotreachthesessionbustocheckthepaneli = セッションバスに接続できなかったため、パネルアイコンを確認できませんでした

linux.doctor.couldnotreadloginsessionsx = ログインセッションを読み取れませんでした: { $error }

linux.doctor.couldnotstarttheprobex = プローブを開始できませんでした: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = { $literal1 }が設定されていません。{ $literal3 }のグラフィカルセッションから{ $literal2 }を起動してください

linux.doctor.failedcount = { $count ->
   *[other] 失敗{ $count }件
}

linux.doctor.followingsessionxwayland = セッション{ $session }に追従中 (wayland)

linux.doctor.followingsessionxx11onx = セッション{ $session }に追従中 ({ $display }のx11)

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 }には拡張機能が必要です。{ $literal2 }を実行してください

linux.doctor.gstreamerelements = { $count ->
   *[other] { $literal1 }のエレメント{ $elements }がありません。{ $literal2 }とgood/baseのプラグインパッケージをインストールしてください
}

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = { $literal1 }を初期化できませんでした: { $error }。{ $literal1 } 1.xをインストールしてください

linux.doctor.label.desktopsession = デスクトップセッション

linux.doctor.label.fail = 失敗

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = なし

linux.doctor.label.ok = OK

linux.doctor.label.panelicon = パネルアイコン

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = セッションの種類

linux.doctor.label.synchealth = 同期の状態

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = 警告
linux.doctor.label.windows = アプリのウィンドウ

linux.doctor.label.x11capture = x11の画面受け取り

linux.doctor.nodesktopsessionofyoursonthis = このコンピューターに自分のデスクトップセッションがありません。画面と音声には、デスクトップセッションが必要です

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = このコンピューターに自分のデスクトップセッションがありません。ここでログインするまで、画面と音声は待機します (リモートでログインしたセッションは対象になりません)

linux.doctor.notapplicablenognomeshellonthesessionbus = 該当なし (セッションバスに{ $literal1 } Shellがありません)

linux.doctor.notapplicablenox11display = 該当なし ({ $literal1 }ディスプレイがありません)

linux.doctor.notapplicablewaylandsession = 該当なし (waylandセッション)

linux.doctor.notregisterednotneededonx11usingximagesrc = 登録されていませんが、{ $literal1 }では不要です ({ $literal2 }を使用)

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = OK{ $ws1 }ブラウザの登録      { $ws2 }chrome、chromium、edge、firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = OK{ $ws1 }firefox (snap){ $ws2 }solstoneアプリの起動が許可されています

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = OK{ $ws1 }firefox (snap){ $ws2 }solstoneアプリの起動を許可するかどうかを、1回だけ尋ねます

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = { $literal1 }がセッションバスに登録されていません。{ $literal2 }をインストールまたは起動してください

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = { $literal1 }はセッションバスに登録されています

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = pipewiresrc、vp8enc、webmmuxを利用できます

linux.doctor.probepanickedinspectservicelogsandretry = プローブでpanicが発生しました。サービスのログを調べて、もう一度お試しください

linux.doctor.pulseaudiocompatibleserverreachable = { $literal1 }互換サーバーに接続できます

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = { $literal1 }互換サーバーに接続できません: { $error }。{ $literal2 } Pulseまたは{ $literal1 }を起動してください

linux.doctor.screenaudioanddesktopactivityareoff = 画面、音声、デスクトップのアクティビティはオフです

linux.doctor.sessionbusprobefailedxstartagraphicalsession = セッションバスのプローブに失敗しました: { $error }。グラフィカルセッションを開始して、{ $literal1 }がインストールされていることを確認してください

linux.doctor.sessionbusunreachablexstartagraphicalsession = セッションバスに接続できません: { $error }。グラフィカルセッションを開始して、{ $literal1 }がインストールされていることを確認してください

linux.doctor.summary = { $ws1 }doctor: チェック10件、{ $failed }、{ $warnings }

linux.doctor.systemctlusernotreachableruninsideasystemdus = { $literal1 }に接続できません。アカウントのsystemdセッション内で実行してください

linux.doctor.systemctlusernotreachablexruninsideasystemd = { $literal1 }に接続できません: { $error }。アカウントのsystemdセッション内で実行してください

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = { $literal1 }の拡張機能はインストール済みですが、オフです。{ $literal2 }を実行してください

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = { $literal1 }の拡張機能はオンですが、パネルアイコンはまだありません。この状態が続く場合は、ログアウトしてもう一度ログインしてください

linux.doctor.thepaneliconextensionisinstalledlogoutandba = パネルアイコンの拡張機能はインストール済みです。完了するには、ログアウトしてもう一度ログインしてください

linux.doctor.thisdesktopcanshowthepanelicon = このデスクトップはパネルアイコンを表示できます

linux.doctor.timedoutafter2schecktheuserdbussessionand = 2秒でタイムアウトしました。アカウントのD-Busセッションと{ $literal1 }を確認してください

linux.doctor.unrecognizedsessiontypexwaylandorx11required = セッションの種類'{ $value }'を認識できません。{ $literal1 }または{ $literal2 }が必要です

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = 警告  { $ws1 }ブラウザの登録      { $ws2 }{ $value1 }の登録がないか、古くなっています。もう一度書き込むには、solstoneアプリを起動してください

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = 警告  { $ws1 }chromium (snap){ $ws2 }solstoneアプリに接続できません。snap版のchromiumには、solstoneアプリを起動する方法がありません。chrome、edge、firefoxのいずれかを使ってください

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = 警告  { $ws1 }firefox (snap){ $ws2 }solstoneアプリの起動を許可するかどうかを、1回だけ尋ねます。doctorは、その回答を読み取れませんでした

linux.doctor.warnfirefoxsnaprefusedaskagain = 警告  { $ws1 }firefox (snap){ $ws2 }firefoxによるsolstoneアプリの起動を許可しないとデスクトップに答えたため、firefoxからは何も受け取りません。もう一度尋ねられるようにするには、次を実行してください:{ $ws3 }{ $command }

linux.doctor.warningcount = { $count ->
   *[other] 警告{ $count }件
}

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = 警告  { $ws1 }{ $id }{ $ws1 }flatpakの中からはsolstoneアプリに接続できません。flatpakの外にインストールしたchrome、edge、firefoxのいずれかを使ってください

linux.doctor.wayland = wayland
linux.doctor.windows.ok = glow、タイル、ジャーナルウィンドウのチェックに合格しました
linux.doctor.windows.other = doctorは、glow、タイル、ジャーナルウィンドウを開けるかどうかを判別できませんでした。ヘルプが必要な場合は、{ $url }にアクセスしてください
linux.doctor.windows.otherjournal = doctorは、ジャーナルウィンドウを開けるかどうかを判別できませんでした。ヘルプが必要な場合は、{ $url }にアクセスしてください
linux.doctor.windows.othertiles = doctorは、glowとタイルを開けるかどうかを判別できませんでした。ヘルプが必要な場合は、{ $url }にアクセスしてください

linux.doctor.x11randrandximagesrcavailable = { $literal1 } RandRと{ $literal2 }を利用できます

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = { $literal1 } RandRは利用できません: { $error }。{ $literal2 }と、XサーバーがRandRに対応していることを確認してください

linux.doctor.x11usingximagesrccapture = x11 ({ $literal1 }で画面を受け取り)

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 }。{ $literal1 }が実行中であることを確認してください

linux.doctor.xdgsessiontypenotsetwaylandor = { $literal1 }が設定されていません。{ $literal2 }または{ $literal3 }が必要です

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = { $literal1 }がありません。{ $literal2 }のgoodプラグインパッケージをインストールしてください

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = 自分のデスクトップセッションが画面の手前にありません。手前に来るまで、画面と音声は待機します

linux.export.savingfromjournal = ジャーナルのコピーを保存しています。

linux.folders.addfolder = フォルダを追加

linux.folders.addfolderplus = + フォルダを追加

linux.folders.allfolders = すべてのフォルダ

linux.folders.alreadyadded = { $folder }はすでに追加されています。

linux.folders.backfillstatus = 最近の日が先に処理され、それより前の日はそのあとに処理されます。進行状況は、ジャーナルの「状態」で確認できます。

linux.folders.bringinmany = { $count }件を取り込む

linux.folders.bringinolder = 以前のファイルを取り込む

linux.folders.bringinone = 1件を取り込む

linux.folders.cantreadmany = ファイル{ $count }個を読み取れませんでした。

linux.folders.cantreadone = ファイル1個を読み取れませんでした。

linux.folders.checkingfolder = このフォルダを確認しています…

linux.folders.chooseatleastone = 取り込む種類を1つ以上選んでください。

linux.folders.choosefolder = フォルダを選択

linux.folders.cli = フォルダ: { $state }

linux.folders.estdays = { $count ->
   *[other] { $display }日分
}

linux.folders.estgloss = 5分以内に続けて変更されたファイルは、1つの区間を共有します。詳細のみのファイルは思考を使いません。

linux.folders.estheading = ジャーナルでの処理の見積もり

linux.folders.estoffline = ジャーナルがオフラインの間、ジャーナルの見積もりは利用できません。このまま確定することもでき、その場合ファイルはこのコンピューターで待機します。

linux.folders.estsegments = { $count ->
   *[other] 約{ $display }個の区間
}

linux.folders.estthoughts = { $count ->
   *[other] 約{ $display }回の思考
}

linux.folders.facetheading = 分野（任意）

linux.folders.facethelpactive = このフォルダの新しい区間は{ $facet }に入ります。

linux.folders.facethelpnone = 分野を選ぶと、このフォルダのすべての区間にその分野が追加されます。

linux.folders.facethelpsetup = このフォルダのすべての区間は{ $facet }に入ります。

linux.folders.facetjournalupdate = 分野を選ぶには、ジャーナルをアップデートしてください。

linux.folders.facetnone = なし

linux.folders.facetoffline = ジャーナルがオフラインの間、分野は利用できません。

linux.folders.facetunpaired = 分野を選ぶには、ジャーナルを接続してください。

linux.folders.fallbackmany = ファイル{ $count }個の内容を追加できなかったため、詳細だけが入りました。

linux.folders.fallbackone = ファイル1個の内容を追加できなかったため、詳細だけが入りました。

linux.folders.finishsetup = { $folder }のセットアップを完了してください。

linux.folders.intro = オンの間、solstoneアプリは選んだフォルダの変更を受け取り、5分間の区間にしてジャーナルに追加します。

linux.folders.journalupdate = ジャーナルのアップデートを待っています。変更はこのコンピューターで待機します。

linux.folders.kind.documents = 書類

linux.folders.kind.documents.desc = PDFと長めの書類。1時間保存がないと、改訂した内容が入ります。

linux.folders.kind.notes = メモ

linux.folders.kind.notes.desc = Markdownとテキストのメモ。編集すると、変更が入ります。

linux.folders.kind.other = ほかのファイル（名前と詳細のみ）

linux.folders.kind.other.desc = インストーラー、音声、動画、そのほかのファイル。名前、サイズ、ファイルの詳細だけが入り、ファイルの中身が入ることはありません。

linux.folders.kind.photos = 写真

linux.folders.kind.photos.desc = 写真とそのほかの画像。

linux.folders.kind.screenshots = スクリーンショット

linux.folders.kind.screenshots.desc = このフォルダに保存されたスクリーンショット。

linux.folders.kind.transcripts = 文字起こし

linux.folders.kind.transcripts.desc = 字幕と保存済みの文字起こし。

linux.folders.kindsgoingforward = これらの種類の変更は、今後の分から適用されます。すでにジャーナルにあるものは残ります。

linux.folders.label = フォルダ

linux.folders.many = フォルダ{ $count }個

linux.folders.missing = { $folder }は、もうこのコンピューターにありません。

linux.folders.mount.confirmaction = このマウントから読み取る

linux.folders.mount.confirmempty = 確定すると、solstoneアプリは、このフォルダにある、選んだ条件に合う可能性のあるファイルをこのマウント済みドライブから読み取り、条件に合ったものをジャーナルに追加できるようになります。読み取るときに、ファイルがネットワーク経由でダウンロードされることがあります。読み取るのは、選んだ種類と期間に合う可能性のあるファイルだけで、一度に数個ずつです。solstoneアプリは、ファイルがジャーナルに入るとすぐに、それぞれの一時コピーを削除します。マウント自体がキャッシュしたコピーは、マウントが消去するまで残ります。

linux.folders.mount.confirmsize = { $count ->
   *[other] 確定すると、solstoneアプリは、このマウント済みドライブからファイル{ $formatted }個（約{ $size }）を読み取り、条件に合ったものをジャーナルに追加できるようになります。読み取るときに、ファイルがネットワーク経由でダウンロードされることがあります。読み取るのは、選んだ種類と期間に合う可能性のあるファイルだけで、一度に数個ずつです。solstoneアプリは、ファイルがジャーナルに入るとすぐに、それぞれの一時コピーを削除します。マウント自体がキャッシュしたコピーは、マウントが消去するまで残ります。
}

linux.folders.mount.confirmtitle = このマウント済みドライブのファイルを読み取りますか？

linux.folders.mount.heading = このマウント済みドライブのファイル

linux.folders.mount.holdbackoff = { $count ->
   *[other] ファイル{ $formatted }個（{ $size }）が、読み取りエラーのあとの再試行を待っています。
}

linux.folders.mount.holdmetered = { $count ->
   *[other] ファイル{ $formatted }個（{ $size }）が、定額制の接続を待っています。
}

linux.folders.mount.holdpowersaver = { $count ->
   *[other] ファイル{ $formatted }個（{ $size }）が、省電力モードがオフになるのを待っています。
}

linux.folders.mount.holdsleeping = { $count ->
   *[other] ファイル{ $formatted }個（{ $size }）が、このコンピューターのスリープが解除されるのを待っています。
}

linux.folders.mount.offnote = マウント済みドライブのファイルを読み取ると、ネットワーク経由でダウンロードされることがあります。そのため、これをオンにするまで、solstoneアプリはマウントからのファイルの読み取りを控えます。

linux.folders.mount.onnote = 読み取るのは、選んだ種類と期間に合う可能性のあるファイルだけで、一度に数個ずつです。マウント自体がキャッシュしたコピーは、マウントが消去するまで残ります。

linux.folders.mount.previewoff = { $count ->
   *[other] 読み取りがオフのため、このマウント済みドライブにあるファイル{ $formatted }個（{ $size }）はまだ入りません。
}

linux.folders.mount.previewon = { $count ->
   *[other] このマウント済みドライブから読み取るファイル{ $formatted }個（{ $size }）を含みます。
}

linux.folders.mount.reading = { $count ->
   *[other] このマウント済みドライブから、ファイル{ $formatted }個（{ $size }）を読み取っています。
}

linux.folders.mount.toggle = このマウント済みドライブのファイルを読み取る

linux.folders.mount.waitingoff = { $count ->
   *[other] このマウント済みドライブからの読み取りがオフのため、ファイル{ $formatted }個（{ $size }）が待機中です。
}

linux.folders.needattentionmany = フォルダ{ $count }個の確認が必要です

linux.folders.norepeat = すでにジャーナルにある項目が、もう一度取り込まれることはありません。

linux.folders.nothinguntilconfirm = 確定するまで、このフォルダからは何も入りません。

linux.folders.off = このフォルダはオフです。すでにジャーナルにあるものは残ります。

linux.folders.oncount = { $count ->
       *[other] { $count }個オン
    }

linux.folders.oneintro = オンの間、solstoneアプリは{ $folder }の変更を受け取り、5分間の区間にしてジャーナルに追加します。

linux.folders.openfolder = { $folder }を開く

linux.folders.otheroff = 選んだ種類だけがジャーナルに入ります。そのファイルが大きすぎるか読み取れない場合は、名前と詳細だけが入ります。

linux.folders.otheron = 選んだ種類以外のファイルは、種類を判別できないものも含めて、名前と詳細だけがジャーナルに入ります。選んだ種類のファイルでも、大きすぎるか読み取れない場合は、名前と詳細として入ります。

linux.folders.overlapbody = 両方の場所にあるファイルは、ジャーナルに2回入る可能性があります。別のフォルダを選ぶことも、このままこのフォルダを使うこともできます。

linux.folders.overlapchoose = 別のフォルダを選択

linux.folders.overlapfact.folder = { $name }フォルダと重なっています。

linux.folders.overlapfact.obsidian = Obsidianの保管庫（Vault）「{ $name }」と重なっています。

linux.folders.overlapfact.screenshots = スクリーンショットのフォルダ（{ $name }）と重なっています。

linux.folders.overlapheading.folder = このフォルダは{ $name }フォルダと重なっています。

linux.folders.overlapheading.obsidian = このフォルダはObsidianの保管庫（Vault）「{ $name }」と重なっています。

linux.folders.overlapheading.screenshots = このフォルダはスクリーンショットのフォルダ（{ $name }）と重なっています。

linux.folders.overlapoverride = このままこのフォルダを使う

linux.folders.pageprogresscount = { $count ->
       *[other] { $total }件中{ $done }件がジャーナルにあります
    }

linux.folders.pausedcomputer = 変更はこのコンピューターで待機します。

linux.folders.pausedcount = { $count ->
       *[other] { $count }個一時停止中
    }

linux.folders.pausedfolder = このフォルダの同期を一時停止しました。再開するまで、変更はこのコンピューターで待機します。

linux.folders.photos.chooseinjournal = 取り込む内容を選択

linux.folders.photos.chooseolderinjournal = ジャーナルで以前の写真を選択

linux.folders.photos.exportgeneric = 写真のエクスポートのようです。詳しくは、ジャーナルを開いてください。

linux.folders.photos.exporttakeout = Google Takeoutのエクスポートのようです。詳しくは、ジャーナルを開いてください。

linux.folders.photos.futureonlynote = 今後追加される新しい写真に適用されます。以前の写真は、スキャンしてジャーナルで選ばない限り、そのままです。

linux.folders.photos.heading = このフォルダの写真

linux.folders.photos.interpretation = フォルダの種類

linux.folders.photos.interpretationnote = 個人の写真コレクションでは、このフォルダにある日付のある写真の中からジャーナルが選べます。混在フォルダでは、日付があって、プラスの評価、キャプション、キーワードのいずれかが付いている写真か、ジャーナルで含めた写真でない限り、写真は含めません。

linux.folders.photos.keeporiginals = 元の写真ファイルを残す

linux.folders.photos.keeporiginalsnote = デフォルトでは、選んだ写真の小さなコピーが入ります。オンにすると、今後新しく選んだ写真について、元のファイル（対応している形式で最大64 MB）を残します。すでにジャーナルにある写真はそのままです。

linux.folders.photos.mixed = 混在フォルダ

linux.folders.photos.openjournal = ジャーナルで開く

linux.folders.photos.personal = 個人の写真コレクション

linux.folders.photos.scanolder = 以前の写真をスキャン

linux.folders.photos.setupintro = solstoneアプリは、ここに何があるかをジャーナルが数えられるように、まず写真の詳細をスキャンします。今後は条件に合う新しい写真が入り、以前の写真は、どこまでさかのぼるかをジャーナルで選ぶまでそのままです。

linux.folders.photos.spanactivityonly = この期間は、このフォルダにある写真以外のすべてに適用されます。以前の写真はそのままです。

linux.folders.photos.status = { $count ->
       *[other] 選んだ写真{ $selected }枚中{ $inJournal }枚がジャーナルにあります
    }

linux.folders.photos.statuschoose = スキャンが完了しました。ジャーナルを開いて枚数を確認し、取り込む内容を選んでください。

linux.folders.photos.statusinjournal = { $count ->
       *[other] 写真{ $display }枚がジャーナルにあります
    }

linux.folders.photos.statusnewonlyolder = 新しい写真を待っています。ジャーナルを開いて枚数を確認し、以前の写真を選んでください。

linux.folders.photos.statusnone = 選んだ写真はまだありません。

linux.folders.photos.statusolderscanned = 以前の写真のスキャンが完了しました。ジャーナルを開いて枚数を確認し、どこまでさかのぼるかを選んでください。

linux.folders.photos.statusoriginals = { $count ->
       *[other] 元のファイル{ $display }個を選択済み
    }

linux.folders.photos.statuspaused = 写真の選択は一時停止中です。現在は写真は入りません。

linux.folders.photos.statusscanning = 写真の詳細をスキャンしています… スキャン中は、写真は入りません。

linux.folders.photos.statusscanpaused = 写真のスキャンは一時停止中です。詳細のスキャンを完了するには、再開してください。

linux.folders.photos.statusundated = { $count ->
       *[other] 撮影日のない写真が{ $display }枚あります。ジャーナルで確認してください。
    }

linux.folders.photos.statuswaitingnew = 新しい写真を待っています。

linux.folders.photos.unavailablecount = { $count ->
       *[other] 写真{ $display }枚は利用できません
    }

linux.folders.photos.useselection = ジャーナルを使って写真を選ぶ

linux.folders.photos.useselectionoff = 既存の写真はそのままです。オンにすると、今後追加される新しい写真にだけ適用されます。

linux.folders.photos.useselectionon = solstoneアプリは、ファイル全体を読み取る前に写真の詳細を読み取り、どの写真を取り込むかをジャーナルが選べるようにします。

linux.folders.photos.waitingdevice = { $count ->
   *[other] 写真{ $display }枚がこのコンピューターで待機中
}

linux.folders.preview = プレビュー

linux.folders.previewcontentcount = { $count ->
   *[other] 内容ありのファイル{ $display }個（{ $size }）
}

linux.folders.previewfailed = このフォルダを読み取れず、中身を数えられませんでした。

linux.folders.previewmetacount = { $count ->
   *[other] ほかのファイル{ $display }個（詳細のみ）
}

linux.folders.previewspancount = { $count ->
   *[other] { $display }件 · { $start }～{ $end }
}

linux.folders.previewzero = 選択した既存の項目は0件

linux.folders.refused = solstoneアプリはこのフォルダを開けません。別のフォルダを選択してください。

linux.folders.remove = フォルダを外す

linux.folders.removebody = このフォルダからは、これ以上何もジャーナルに入りません。すでにジャーナルにあるものは残り、{ $folder }の中身は何も変わりません。

linux.folders.removeheading = { $folder }をsolstoneアプリから外しますか？

linux.folders.scopenote = サブフォルダも含みます。ダウンロードが終わっていないファイルは完了するまで待機し、隠しファイルはスキップされます。

linux.folders.startfromtoday = 今日から始める

linux.folders.stays = フォルダからファイルを削除しても、一時停止しても、オフにしても、すでにジャーナルにあるものは残ります。

linux.folders.tileprogresscount = { $count ->
   *[other] { $folder } · { $total }件中{ $display }件がジャーナルにあります
}

linux.folders.two = { $first }、{ $second }

linux.folders.unmounted = { $folder }は現在マウントされていません。

linux.folders.unpaired = ジャーナルを接続するまで、変更はこのコンピューターで待機します。

linux.folders.unreadable = { $folder }を読み取れません。

linux.folders.waiting = { $count }件が同期待ち

linux.folders.whatcomesin = 取り込む内容

linux.glow.close.a11y = glowを閉じる

linux.glow.editor.placeholder.a11y = 入力した考え

linux.glow.guide.desktop.body = 音声モードではマイクがオンになり、共有したものは直接ジャーナルに入ります。glowを使うと、自分の声をジャーナルに教えることにもなります。

linux.glow.guide.desktop.cta = わかりました

linux.glow.guide.desktop.title = glowのしくみ

linux.glow.guide.footer.desktop = 文字を入力すると、マイクはミュートされます。ほかへの切り替え、最小化、画面のロックでも、glowは終わります。

linux.glow.guide.motion.pause.a11y = アニメーションを一時停止

linux.glow.guide.motion.play.a11y = アニメーションを再生

linux.glow.guide.tile.finish.caption.winlinux = Esc、Ctrl+W、または右上にカーソルを合わせて×

linux.glow.guide.tile.finish.title = 終える

linux.glow.guide.tile.open.caption.linux = アプリ内でCtrl+G · システムトレイまたはglowの設定

linux.glow.guide.tile.open.title = glowを開く

linux.glow.guide.tile.type.caption.desktop = 中央をクリックするか、文字を入力

linux.glow.guide.tile.type.title = 代わりに文字を入力

linux.glow.guide.tile.voice.caption.winlinux = 端をクリックするか、Ctrl+Shift+M

linux.glow.guide.tile.voice.title = 音声に戻る

linux.glow.home.action.hint.desktop = 話したり文字を入力したりしてジャーナルに残せる、非公開のスペースを開きます

linux.glow.menu.item = glowを開く

linux.glow.mode.type.a11y = 文字入力に切り替える

linux.glow.mode.voice.a11y = 音声に切り替える

linux.glow.name = glow

linux.glow.settings.guide.button = glowのしくみを表示

linux.glow.settings.inputs.heading = 入力

linux.glow.settings.mic.default = システムのデフォルト

linux.glow.settings.mic.label = マイク

linux.glow.settings.mic.listfailed = マイクを一覧表示できませんでした

linux.glow.settings.mic.none = マイクが見つかりません

linux.glow.settings.mic.selectedmissing = { $name }は接続されていません

linux.glow.settings.savefailed = glowの設定を保存できませんでした。しばらくしてから、もう一度お試しください。

linux.glow.settings.scene.garden = 庭

linux.glow.settings.scene.heading = シーン

linux.glow.settings.scene.stars = 星

linux.glow.settings.sensitivity.heading = 声の感度

linux.glow.settings.sensitivity.help = 静かな声に、シーンがどのくらい強く反応するかを設定します。

linux.glow.settings.sensitivity.reset = 3xにリセット

linux.glow.state.cantopenhere = このコンピューターではまだglowを開けません。直し方を見る
linux.glow.state.miclost = マイクの接続が切れました · 文字入力に切り替えました

linux.glow.state.micmissing = マイクが見つかりません · 文字入力のみ

linux.glow.state.micselectedmissing = 選択したマイクは接続されていません · 文字入力のみ

linux.glow.state.micunavailable = マイクは利用できません · 文字入力のみ

linux.glow.state.notready = このデバイスでは、glowの準備がまだできていません。ジャーナルからのセットアップをまだ完了する必要があります。

linux.glow.state.notready.retry = 再試行

linux.glow.state.openfailed = 現在、glowを開けません。しばらくしてから、もう一度お試しください。
linux.glow.state.nolock = glowを開けません: 画面のロックを確認できません。詳細を見る
linux.glow.state.nolock.details = サポート向けの詳細:
linux.glow.state.nolock.explain = glowは、画面がロックされているかどうかをアプリが判別できる場合にのみ開きます。画面をロックしたときに閉じられるようにするためです。このコンピューターでは、アプリはそれを判別できませんでした。ヘルプが必要な場合は、{ $url }にアクセスしてください。
linux.glow.state.nolock.notice = 画面がいつロックされたかをアプリが判別できないため、glowを開けません。詳細を見るには、solstoneアプリを開いて「glow」を選んでください。

linux.glow.state.savefailed.generic = このデバイスにglowを保存できませんでした。しばらくしてから、もう一度お試しください。

linux.glow.state.savefailed.storagefull = ストレージがいっぱいのため、glowを保存できませんでした。このデバイスの空き容量を増やして、もう一度お試しください。

linux.glow.state.sendconflict = glowをジャーナルに追加できなかったため、このデバイスに残っています。

linux.home.addmoresub = このコンピューター、ジャーナル、インポート

linux.home.allpausedcount = { $count ->
       *[other] 一時停止中（{ $display }）
    }

linux.home.allrunningcount = { $count ->
       *[other] バックグラウンドで実行中（{ $display }）
    }

linux.home.discoverynotnow = 今はしない

linux.home.discoveryobsidianheading = このコンピューターで見つかりました: Obsidian

linux.home.discoveryobsidianmany = { $count ->
   *[other] 利用できる保管庫（Vault）が{ $display }個あります。1つ選ぶと、メモをジャーナルに取り込めます。
}

linux.home.discoveryobsidianone = Obsidianをセットアップすると、{ $vault }のメモをジャーナルに取り込めます。

linux.home.discoveryturnon = セットアップ

linux.home.pausedcount = { $count ->
       *[other] { $display }個が一時停止中
    }

linux.home.runningcount = { $count ->
       *[other] { $display }個がバックグラウンドで実行中
    }

linux.home.runningpausedpair = { $running }、{ $paused }

linux.home.tile.a11y.hint = このタイルを開きます

linux.home.tile.a11y.kind = タイル

linux.home.tile.a11y.moved = { $count }個中{ $position }番目に移動しました

linux.home.tile.menu.earlier = 前へ移動

linux.home.tile.menu.later = 後ろへ移動

linux.home.tile.menu.unpin = ホームから外す

linux.home.tile.offline = 接続すると開きます

linux.home.tile.origin.agent = 作成元: { $agent }

linux.home.tile.origin.file = ファイルから追加

linux.home.tile.origin.record = @{ $handle }より

linux.home.tile.origin.record.nohandle = 公開タイル

linux.import.allhistory = ジャーナルのすべてのインポート履歴

linux.import.attention = 要確認

linux.import.cancel.a11y = { $name }をキャンセル

linux.import.cannotconvert = このデバイスはこの写真を変換できません

linux.import.checkingdetail = ファイル全体を確認しています

linux.import.checkingfile = ファイルを確認しています

linux.import.delivered = ジャーナルに届きました

linux.import.discovery.a11ydismiss = { $name }を無視

linux.import.discovery.a11yimport = { $name }をインポート

linux.import.discovery.a11yimportblogger = { $name }からBloggerをインポート

linux.import.discovery.a11yimportkeep = { $name }からGoogle Keepをインポート

linux.import.discovery.a11yimportkeepblogger = { $name }からGoogle KeepとBloggerをインポート

linux.import.discovery.a11yrecover = { $name }を再表示

linux.import.discovery.a11yreveal = { $name }を「ファイル」で表示

linux.import.discovery.actioncancel = キャンセル

linux.import.discovery.actioncheckagain = もう一度確認

linux.import.discovery.actioncheckanother = 別のフォルダを確認…

linux.import.discovery.actioncheckdefault = { $folder }を確認

linux.import.discovery.actionchecknow = 今すぐ確認

linux.import.discovery.actionchooseanother = 別のフォルダを選択…

linux.import.discovery.actionchoosefolder = フォルダを選択…

linux.import.discovery.actionchooselocal = ローカルフォルダを選択…

linux.import.discovery.actionclose = 結果を閉じる

linux.import.discovery.actiondismiss = 無視

linux.import.discovery.actionimport = インポート…

linux.import.discovery.actionimportblogger = Bloggerをインポート…

linux.import.discovery.actionimportkeep = Google Keepをインポート…

linux.import.discovery.actionimportkeepblogger = Google KeepとBloggerをインポート…

linux.import.discovery.actionreveal = 「ファイル」で表示

linux.import.discovery.actionshowagain = 再表示

linux.import.discovery.actionswitchrepeat = 繰り返しの確認を{ $folder }に切り替える

linux.import.discovery.actiontryagain = 再試行

linux.import.discovery.actionturnoff = オフにする

linux.import.discovery.alldismissed = この確認で見つかった候補は、すべて無視しました。

linux.import.discovery.cancelled = 確認をキャンセルしました。

linux.import.discovery.checkedheader = { $folder }を確認済み · { $when }

linux.import.discovery.checkingdetail = ファイル名と、ローカルのZIPのファイル一覧を読み取っています。

linux.import.discovery.checkingfolder = { $folder }を確認しています…

linux.import.discovery.confirmbtnentire = ファイル全体をインポート

linux.import.discovery.confirmbtnfile = ファイルをインポート

linux.import.discovery.confirmbtnleave = ここに残す

linux.import.discovery.confirmbtnsendentire = ファイル全体を送信

linux.import.discovery.confirmdestination = 取り込み先

linux.import.discovery.confirmhealthsized = { $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを1時間保管するため、何かを追加する前にプレビューして確認できます。実行が終わると、ジャーナルはアップロードしたコピーを自動で削除します。

linux.import.discovery.confirmhealthunsized = ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを1時間保管するため、何かを追加する前にプレビューして確認できます。実行が終わると、ジャーナルはアップロードしたコピーを自動で削除します。

linux.import.discovery.confirmmixedbloggersized = このインポートで取り込むのはBloggerのみですが、{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmmixedbloggerunsized = このインポートで取り込むのはBloggerのみですが、ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmmixedgeminisized = このインポートで取り込むのはGeminiのアクティビティのみですが、{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。ただし、ジャーナルでGeminiの「元のファイルを残す」がオンの場合は削除しません。

linux.import.discovery.confirmmixedgeminiunsized = このインポートで取り込むのはGeminiのアクティビティのみですが、ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。ただし、ジャーナルでGeminiの「元のファイルを残す」がオンの場合は削除しません。

linux.import.discovery.confirmmixedkeepbloggersized = このインポートで取り込むのはGoogle KeepとBloggerのみですが、{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmmixedkeepbloggerunsized = このインポートで取り込むのはGoogle KeepとBloggerのみですが、ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmmixedkeepsized = このインポートで取り込むのはGoogle Keepのみですが、{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmmixedkeepunsized = このインポートで取り込むのはGoogle Keepのみですが、ファイル全体が、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmregularautoremovesized = この{ $size }のファイルは、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmregularautoremoveunsized = このファイルは、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmregularkeepablesized = この{ $size }のファイルは、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。ただし、ジャーナルでこの形式の「元のファイルを残す」がオンの場合は削除しません。

linux.import.discovery.confirmregularkeepableunsized = このファイルは、インポート処理のためにジャーナルに送られます。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。ただし、ジャーナルでこの形式の「元のファイルを残す」がオンの場合は削除しません。

linux.import.discovery.confirmwithphotosbloggersized = Google フォトも含む{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはBloggerのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmwithphotosbloggerunsized = Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはBloggerのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmwithphotoskeepbloggersized = Google フォトも含む{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle KeepとBloggerのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmwithphotoskeepbloggerunsized = Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle KeepとBloggerのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmwithphotoskeepsized = Google フォトも含む{ $size }のファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle Keepのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.confirmwithphotoskeepunsized = Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle Keepのみで、Google フォトは取り込みません。ジャーナルはファイルを確認し、インポートが完了すると、アップロードしたコピーを自動で削除します。

linux.import.discovery.defermark = エクスポートを確認する前に、ジャーナルのしるしを確認してください。手動でファイルを選ぶことはできます。

linux.import.discovery.deferoffline = 現在ジャーナルに接続できないため、ジャーナルがどのエクスポート形式に対応しているかを、このアプリは確認できません。手動でファイルを選ぶか、接続してからもう一度お試しください。

linux.import.discovery.deferunpaired = ここでエクスポートを見つけるには、ジャーナルを接続してください。どの形式に対応しているかは、ジャーナルがこのアプリに伝えます。手動でファイルを選ぶことはできます。

linux.import.discovery.deferunsupported = ここで対応しているエクスポートを見つけるには、ジャーナルをアップデートしてください。手動でファイルを選ぶことはできます。

linux.import.discovery.detailsb1 = 調べるのは、選んだフォルダの直下にあるファイルと、そこにあるローカルのZIPファイル内のファイル一覧だけです。

linux.import.discovery.detailsb2 = 項目の中身を読み取ることも、アーカイブを展開することも、ファイル名、パス、一致した結果をこのコンピューターの外に送信することもありません。

linux.import.discovery.detailsb3 = クラウド上のみのファイル、ダウンロード中のファイル、隠しファイル、リンク、暗号化されたアーカイブまたは読み取れないアーカイブはスキップします。

linux.import.discovery.detailsb4 = 同期中のフォルダとは別のものです。確認をオフにしても、それらのフォルダには影響しません。

linux.import.discovery.detailstoggle = 確認で調べる内容

linux.import.discovery.dismissedtoggle = 無視した候補（{ $count }）

linux.import.discovery.emptyclean = { $folder }には、対応しているエクスポートは見つかりませんでした。

linux.import.discovery.emptypartial = { $folder }には、対応しているエクスポートは見つかりませんでした。ただし、一部の項目は確認できませんでした。

linux.import.discovery.heading = エクスポートの検索

linux.import.discovery.issueaccess = solstoneアプリはこの項目を開けませんでした。フォルダの権限を確認するか、別のフォルダを選択してください。

linux.import.discovery.issuechanged = この項目は、前回の確認のあとに変更されました。更新された詳細を確認して、選び直してください。

linux.import.discovery.issuefailed = この項目のインポートを準備できませんでした。もう一度確認してから、再試行してください。

linux.import.discovery.issuegone = その項目は、もう{ $folder }にありません。一覧を更新するには、もう一度確認してください。

linux.import.discovery.issueunavailable = このインポートについて、ジャーナルを確認できませんでした。ジャーナルとの接続を確認して、もう一度お試しください。

linux.import.discovery.kindblogger = Bloggerのエクスポートの可能性

linux.import.discovery.kindchat = チャットのエクスポートの可能性

linux.import.discovery.kindenex = Evernoteのエクスポートの可能性

linux.import.discovery.kindgemini = Geminiのアクティビティのエクスポートの可能性

linux.import.discovery.kindhealth = Apple Healthのエクスポートの可能性

linux.import.discovery.kindjournal = Appleのジャーナルアプリのエクスポートの可能性

linux.import.discovery.kindkeep = Google Keepのエクスポートの可能性

linux.import.discovery.kindkeepblogger = Google KeepとBloggerのエクスポートの可能性

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = 混在ZIP · これを選ぶと、インポート処理のためにファイル全体がジャーナルに送られます。完了すると、ジャーナルはアップロードしたコピーを削除します。ただし、Geminiの「元のファイルを残す」がオンの場合は削除しません。

linux.import.discovery.mixedcaveatphotosdualblogger = 写真のスキャンは、ファイル全体をコピーせずに元の場所のまま行い、思い出に残る写真だけが入ります。Bloggerをインポートする場合は、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られ、入るのはBloggerだけです。

linux.import.discovery.mixedcaveatphotosdualkeep = 写真のスキャンは、ファイル全体をコピーせずに元の場所のまま行い、思い出に残る写真だけが入ります。Google Keepをインポートする場合は、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られ、入るのはGoogle Keepだけです。

linux.import.discovery.mixedcaveatphotosdualkeepblogger = 写真のスキャンは、ファイル全体をコピーせずに元の場所のまま行い、思い出に残る写真だけが入ります。Google KeepとBloggerをインポートする場合は、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られ、入るのはGoogle KeepとBloggerだけです。

linux.import.discovery.mixedcaveatphotosnotesblogger = 混在ZIP · これを選ぶと、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはBloggerのみで、Google フォトは取り込みません。完了すると、ジャーナルはアップロードしたコピーを削除します。

linux.import.discovery.mixedcaveatphotosnoteskeep = 混在ZIP · これを選ぶと、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle Keepのみで、Google フォトは取り込みません。完了すると、ジャーナルはアップロードしたコピーを削除します。

linux.import.discovery.mixedcaveatphotosnoteskeepblogger = 混在ZIP · これを選ぶと、Google フォトも含むファイル全体が、インポート処理のためにジャーナルに送られます。このインポートで取り込むのはGoogle KeepとBloggerのみで、Google フォトは取り込みません。完了すると、ジャーナルはアップロードしたコピーを削除します。

linux.import.discovery.mixedcaveattakeout = 混在ZIP · これを選ぶと、インポート処理のためにファイル全体がジャーナルに送られます。完了すると、ジャーナルはアップロードしたコピーを削除します。

linux.import.discovery.onetimeaccess = solstoneアプリは{ $folder }を開けませんでした。フォルダの権限を確認するか、別のフォルダを選択してください。

linux.import.discovery.onetimecloudbody = このコンピューターにある別のフォルダを試すか、エクスポートファイルを自分で選んでください。

linux.import.discovery.onetimecloudheadline = solstoneアプリは{ $folder }を確認できません

linux.import.discovery.otherheader = 1回だけの確認 · { $folder }

linux.import.discovery.othersubnote = 繰り返しの確認は{ $repeatfolder }のままです。

linux.import.discovery.overlaponetime = { $folder }は、フォルダでも同期しています。ここでのエクスポートの確認はそれとは別で、フォルダでの同期には影響しません。

linux.import.discovery.overlaprepeat = { $folder }は、フォルダでも同期しています。ここでのエクスポートの確認はそれとは別で、オフにしてもフォルダでの同期は続きます。

linux.import.discovery.oversizechip = 大きすぎます

linux.import.discovery.oversizedetailsized = { $size } · このファイルは、インポートの上限の{ $limit }を超えています。サービスが小さめのエクスポートを提供している場合は、代わりにそれをリクエストしてください。

linux.import.discovery.oversizedetailunsized = このファイルは、インポートの上限の{ $limit }を超えています。サービスが小さめのエクスポートを提供している場合は、代わりにそれをリクエストしてください。

linux.import.discovery.pausedaccessbody = 以前の候補は非表示になりました。確認を再開するには、アクセスできる状態に戻すか、別のフォルダを選択してください。

linux.import.discovery.pausedaccessheadline = 確認は一時停止中 · solstoneアプリは{ $folder }にアクセスできません

linux.import.discovery.pausedcloudbody = このコンピューターにある別のフォルダを試すか、{ $folder }からエクスポートファイルを自分で選んでください。

linux.import.discovery.pausedcloudheadline = 確認は一時停止中 · solstoneアプリは{ $folder }を確認できません

linux.import.discovery.reasonblogger = ZIPのファイル一覧が、Bloggerのエクスポートに一致しています。

linux.import.discovery.reasonchat = ZIPのファイル一覧に、conversations.jsonが含まれています。ChatGPTとClaudeのどちらなのかは、ジャーナルが判別します。

linux.import.discovery.reasonenex = .enexファイル。

linux.import.discovery.reasongemini = ZIPのファイル一覧が、Geminiのアクティビティのエクスポートに一致しています。

linux.import.discovery.reasonhealth = ZIPのファイル一覧が、Apple Healthのエクスポートに一致しています。

linux.import.discovery.reasonjournalfolder = フォルダが、Appleのジャーナルアプリのエクスポートの構成に一致しています。

linux.import.discovery.reasonjournalzip = ZIPのファイル一覧が、Appleのジャーナルアプリのエクスポートに一致しています。

linux.import.discovery.reasonkeep = ZIPのファイル一覧が、Google Keepのエクスポートに一致しています。

linux.import.discovery.reasonkeepblogger = ZIPのファイル一覧が、Google KeepとBloggerに一致しています。

linux.import.discovery.reasonmixedblogger = ZIPのファイル一覧がBloggerに一致していて、ほかのファイルも含まれています。

linux.import.discovery.reasonmixedgemini = ZIPのファイル一覧がGeminiのアクティビティに一致していて、ほかのファイルも含まれています。

linux.import.discovery.reasonmixedkeep = ZIPのファイル一覧がGoogle Keepに一致していて、ほかのファイルも含まれています。

linux.import.discovery.reasonmixedkeepblogger = ZIPのファイル一覧がGoogle KeepとBloggerに一致していて、ほかのファイルも含まれています。

linux.import.discovery.reasonphotosblogger = ZIPのファイル一覧が、Google フォトとBloggerに一致しています。

linux.import.discovery.reasonphotoskeep = ZIPのファイル一覧が、Google フォトとGoogle Keepに一致しています。

linux.import.discovery.reasonphotoskeepblogger = ZIPのファイル一覧が、Google フォト、Google Keep、Bloggerに一致しています。

linux.import.discovery.repeatactiveidle = { $folder }を自動で確認しています

linux.import.discovery.repeatmeta = 最終確認: { $when }

linux.import.discovery.repeatmetapartial = 最終確認: { $when } · 一部の項目をスキップ

linux.import.discovery.repeatoptinempty = リクエストしたエクスポートがまだ届いていない場合、solstoneアプリは{ $folder }をもう一度確認できます。確認するのは、アプリの起動時、このコンピューターのスリープ解除時、インポートを開いたとき、アプリの実行中は約15分ごとです。繰り返しの確認では、ここにあるローカルのZIPファイル内のファイル一覧も調べ、新しいエクスポートが届くと、インポートに件数を表示します。

linux.import.discovery.repeatoptinenable = { $folder }の確認を続ける

linux.import.discovery.repeatoptinheading = { $folder }の確認を続けますか？

linux.import.discovery.repeatoptinmatches = solstoneアプリは{ $folder }をもう一度確認できます。確認するのは、アプリの起動時、このコンピューターのスリープ解除時、インポートを開いたとき、アプリの実行中は約15分ごとです。繰り返しの確認では、ここにあるローカルのZIPファイル内のファイル一覧も調べます。この確認の結果はそのまま残り、あとから届いた新しいエクスポートだけが、インポートに件数で表示されます。

linux.import.discovery.repeatoptinnotnow = 今はしない

linux.import.discovery.scopedefault = ジャーナルがインポートできるエクスポートがないか、{ $folder }を確認します。確認では、ファイル名と、そこにあるローカルのZIPファイル内のファイル一覧を、関係のないZIPファイルも含めて読み取ります。項目の中身は開かれず、項目を選ぶまで何もジャーナルに送られません。

linux.import.discovery.scopemanual = ジャーナルがインポートできるエクスポートがないか確認する、ローカルフォルダを選択してください。確認では、ファイル名と、そこにあるローカルのZIPファイル内のファイル一覧を、関係のないZIPファイルも含めて読み取ります。項目の中身は開かれず、項目を選ぶまで何もジャーナルに送られません。

linux.import.discovery.skippedbody = solstoneアプリは、何も勝手にダウンロードされないように、クラウド上のみのファイルをスキップします。ダウンロード中のファイル、リンク、非表示の項目、暗号化されたZIPファイルまたは読み取れないZIPファイル、一覧の上限を超えるアーカイブもスキップし、非常に大きなフォルダで確認の上限に達した場合は、残りの項目もスキップします。

linux.import.discovery.skippedcounted = { $count ->
   *[other] { $folder }で、確認できなかった{ $count }件をスキップしました。
}

linux.import.discovery.skippedlimit = { $folder }の一部の項目を確認できませんでした。

linux.import.discovery.skippedtoggle = 一部の項目がスキップされた理由

linux.import.discovery.splitgap = { $count ->
   *[other] パート{ $missing }がここになく、パートの総数もわかりません。solstoneアプリは、パートを自動では結合しません。
}

linux.import.discovery.splitguidance = 問題なくインポートするには、必要な製品だけを含む小さめのGoogle Takeoutのエクスポートをリクエストしてください。

linux.import.discovery.splitheading = { $count ->
   *[other] 分割されたエクスポートの可能性 · パートが{ $count }個見つかりました
}

linux.import.discovery.splitunknown = { $count ->
   *[other] ここにあるのはパート{ $parts }だけで、パートの総数はわかりません。solstoneアプリは、パートを自動では結合しません。
}

linux.import.discovery.stopped = { $folder }の確認を停止し、保存されていた候補と、無視した候補の情報を消去しました。すでに選んだインポートには影響しません。

linux.import.discovery.switchbody = { $oldfolder }の確認は停止し、保存されている、無視した候補の情報は消去されます。すでに選んだインポートには影響しません。

linux.import.discovery.switchconfirm = フォルダを切り替える

linux.import.discovery.switchheading = 繰り返しの確認を{ $newfolder }に切り替えますか？

linux.import.discovery.switchkeep = { $oldfolder }のままにする

linux.import.discovery.xdghome = このコンピューターには、個別のダウンロードフォルダが設定されていません。solstoneアプリはホームフォルダ全体を確認しません。代わりに特定のフォルダを選択してください。

linux.import.expired = 期限切れ

linux.import.explanation = ここで選んだファイル、またはこのウィンドウにドロップしたファイルを追加します。ジャーナルが種類を判別します。

linux.import.explanationnodrop = ここで選んだファイルを追加します。ジャーナルが種類を判別します。

linux.import.filecount = { $count ->
   *[other] { $count }個のファイル
}

linux.import.filekind = ジャーナルはこの種類のファイルを受け取れません

linux.import.filemissing = このデバイス上のコピーがありません

linux.import.filenotread = 読み取れませんでした。もう一度追加してください

linux.import.filetoolarge = ジャーナルが受け取れるサイズを超えています

linux.import.fileunreadable = このデバイス上のコピーを読み取れなくなりました。外してから、もう一度ファイルを選んでください。

linux.import.held = 現在、ジャーナルに送信していません。理由はそれぞれに表示されます。

linux.import.integritymismatch = ファイルが完全な状態で届きませんでした。もう一度送信してください。

linux.import.inyourjournalrel = ジャーナルに届きました · { $when }

linux.import.journalrefusal = ジャーナルはこれを受け付けられませんでした。

linux.import.moreimports = ほかのインポート

linux.import.moreimportssub = ジャーナルにあるガイド、オプション、インポート履歴

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = このデバイスには十分な空き容量がありません

linux.import.nospacejournal = 現在、この{ $total }のファイルに十分な空き容量がありません。ジャーナルの保存先の空き容量を確保するか、未完了のインポートをキャンセルしてから、もう一度お試しください。

linux.import.nothingwassaved = このデバイスには何も保存されませんでした。

linux.import.nothingyet = まだありません。

linux.import.pairagain = ジャーナルがこのデバイスを受け付けなくなりました。もう一度ペアリングするまで、インポートはここで待機します。

linux.import.paused = 一時停止中

linux.import.pauseddetail = { $total }中{ $sent }で一時停止中です。ジャーナルの準備ができたら、ここから再開します。

linux.import.progressof = { $total }中{ $sent }

linux.import.progresspercent = { $total }中{ $sent }（{ $percent }%）

linux.import.progressqueued = { $count ->
       *[other] { $total }中{ $sent } · ほか{ $count }件が待機中
    }

linux.import.readyinjournalcount = { $count ->
       *[other] { $count }件をジャーナルで確認できます
    }

linux.import.readytoreview = 確認できます

linux.import.recent.arrived.plain.a11y = { $name }、ジャーナルに届きました、{ $when }。

linux.import.recent.complete = インポート完了

linux.import.recent.complete.a11y = { $name }、インポート完了、{ $when }。ジャーナルで開きます。

linux.import.recent.complete.plain.a11y = { $name }、インポート完了、{ $when }。

linux.import.recent.complete.rel = インポート完了 · { $when }

linux.import.recent.failed = インポートできませんでした

linux.import.recent.failed.a11y = { $name }、インポートできませんでした、{ $when }。ジャーナルで開きます。

linux.import.recent.failed.plain.a11y = { $name }、インポートできませんでした、{ $when }。

linux.import.recent.failed.rel = インポートできませんでした · { $when }

linux.import.recentrow.a11y = { $name }、ジャーナルに届きました、{ $when }。ジャーナルで開きます。

linux.import.remove.a11y = { $name }を外す

linux.import.removeerror = 外せませんでした。もう一度お試しください。

linux.import.removereadytoreview = このデバイス上のコピーを削除します。ジャーナルにある待機中のコピーは、破棄するか、期限が切れるまで残ります。

linux.import.resumingfrom = { $total }中{ $sent }から再開しています

linux.import.reviewcount = { $count ->
       *[other] { $count }件を確認できます
    }

linux.import.reviewdetail = ジャーナルに保存されました。プレビューして確認すると開始します。

linux.import.reviewdetailhour = ジャーナルに保存されました。ジャーナルが待機中のコピーを削除する前に、1時間以内に確認してください。

linux.import.reviewexpireddetail = ジャーナルにある待機中のコピーは期限切れになりました。ファイルは引き続きこのデバイスで保管しています。

linux.import.reviewinjournal = ジャーナルで確認

linux.import.reviewinjournal.a11y = ジャーナルで{ $name }を確認

linux.import.saved = このデバイスに保存しました: { $count }個

linux.import.saving = このデバイスに保存しています: { $total }個中{ $saved }個目

linux.import.sendagain = もう一度確認に送る

linux.import.sendagain.a11y = { $name }をもう一度確認に送る

linux.import.sending = 送信中

linux.import.sendingellipsis = ジャーナルに送信しています…

linux.import.sendingtojournal = ジャーナルに送信しています。

linux.import.sizebytes = { $size } B

linux.import.sizegb = { $size } GB

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.stageddays = { $count ->
       *[other] ジャーナルで{ $display }日分を確認できます。
    }

linux.import.stagedfallback = ジャーナルで確認できます。

linux.import.stagedfile = ジャーナルで{ $file }を確認できます。

linux.import.stagedthoughts = { $count ->
       *[other] ジャーナルで思考{ $display }回分を確認できます。
    }

linux.import.stagedthoughtsdays = { $thoughts ->
       *[other] { $days ->
           *[other] ジャーナルで{ $daysDisplay }日分、思考{ $thoughtsDisplay }回分を確認できます。
    }
    }

linux.import.statusneedsyou = インポートの確認が必要です

linux.import.statusneedsyousub = インポートを開くと、理由を確認できます。

linux.import.statusreadytoreview = { $count ->
       *[other] インポート{ $display }件を確認できます
    }

linux.import.statusreadytoreviewsub = インポートを開き、確認して開始してください。

linux.import.statusrow.a11y = インポート、{ $detail }。

linux.import.steperror = このステップを完了できませんでした。もう一度お試しください。

linux.import.storeerror = このコンピューターのインポートを読み取れませんでした。何も削除されていません。

linux.import.tile.a11y = インポート、{ $state }。{ $detail }。

linux.import.tilediscovery = { $count ->
   *[other] エクスポートの可能性があるもの{ $count }件
}

linux.import.tilediscoverya11y = { $count ->
   *[other] インポート、エクスポートの可能性があるもの{ $count }件
}

linux.import.trynow.a11y = { $name }を今すぐ試す

linux.import.uploadexpired = ジャーナルには、この未完了のインポートがもうありません。最初からやり直すには、もう一度お試しください。

linux.import.waitforjournal = ジャーナルを接続するまで、インポートはこのデバイスで待機します。

linux.import.waitformark = ジャーナルのしるしを確認するまで、インポートは待機します。

linux.import.waitforupdate = ジャーナルがアップデートされるまで、インポートは待機します。

linux.import.waiting = 待機中

linux.import.waitingcount = { $count ->
       *[other] { $count }件待機中
    }

linux.import.waitingdetail = ジャーナルに入るのを待っています

linux.import.waitingforjournal = ジャーナルに入るのを待っています。

linux.import.waitingforjournalshort = ジャーナルを待っています

linux.import.waitingforyourreview = 確認待ち

linux.import.waitingreconnect = ジャーナルの再接続を待っています。

linux.journalmark.journal = ジャーナル: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = ジャーナル: 自分のジャーナル

linux.journalmark.journalnotpaired = ジャーナル: 未ペアリング

linux.journalmark.journalsmarkunavailableright = ジャーナルのしるし: 現在利用できません

linux.journalmark.markwordsyougavedon = 指定されたしるしの語がジャーナルのしるしと一致しないため、このコンピューターはペアリングされていません。語を確認し、ジャーナルから新しいペアリングリンクを取得して、もう一度ペアリングしてください。

linux.journalmark.markwordsyougavedon2 = 指定されたしるしの語が、ジャーナルのしるしと一致しません。

linux.journalmark.notchangedcurrentpairingstays = 変更されていません。現在のペアリングは引き続き使われます。このコンピューターに残していたものは、このリンク経由でそのジャーナルに送られていません。

linux.journalmark.notpairedgetfreshpairing = ペアリングされていません。ジャーナルから新しいペアリングリンクを取得して、このコンピューターをペアリングしてください。

linux.journalmark.pairingcancelledcurrentpairingstays = ペアリングをキャンセルしました。現在のペアリングは引き続き使われます。

linux.journalmark.pairingcancelledgetfreshpairing = ペアリングをキャンセルしました。準備ができたら、ジャーナルから新しいペアリングリンクを取得して、もう一度ペアリングしてください。

linux.journalmark.pastepairinglinkfromjournal = ジャーナルのペアリングリンクを貼り付けてから、Enterキーを押してください:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = セットアップに失敗しました: ペアリングリンクが無効でした。

linux.journalmark.yousaidthismarkdoesn = このしるしはジャーナルに表示されているものと一致しないと答えたため、このコンピューターはペアリングされていません。間違ったリンクを貼り付けたか、何か問題がある可能性があります。ジャーナルから新しいペアリングリンクを取得してもう一度ペアリングするか、{ $literal1 }にメールで連絡してください。お手伝いします。

linux.local.home = 記憶の居場所を作る

linux.local.homeconnected = ジャーナルは接続済みです

linux.local.homefilling = 記憶をジャーナルに入れています

linux.local.homeinvite = ソースはいつでもオンにできます。入ってきたものは、ジャーナルを接続するまで、このデバイスで待機します。

linux.local.homeleft = { $count ->
   *[other] まだジャーナルに届いていない記憶が{ $formatted }件あります
}

linux.local.homewaiting = { $count ->
   *[other] { $formatted }件の記憶がジャーナルを待っています
}

linux.local.homewaitingline = ジャーナルを接続すると、待機中のものがジャーナルに入ります。

linux.metadata.autostartcomment = 共有したものをsolstoneアプリが受け取り、そのすべてがジャーナルに入ります

linux.metadata.autostartname = solstoneアプリ

linux.metadata.gnomedescription = { $command }用のデスクトップのアクティビティヘルパー

linux.metadata.gnomename = solstoneのアクティビティヘルパー

linux.metadata.kwindescription = { $command }用のKWinのアクティビティヘルパー

linux.metadata.kwinname = solstoneのアクティビティヘルパー

linux.metadata.name = solstone

linux.metadata.packagedescription = linux用のsolstoneアプリ。共有した画面と音声をsolstoneアプリが受け取り、そのすべてがジャーナルに入ります。

linux.metadata.packagesummary = linux用のsolstoneアプリ: 共有したものがジャーナルに入ります

linux.metadata.service = linux用のsolstoneアプリ

linux.notification.copied = コピーしました

linux.notification.screenelementsmissing = 画面の受け取りを開始できません: { $literal1 }に{ $elements }がありません。パッケージマネージャーで{ $literal1 }の{ $literal2 }、good、baseプラグインをインストールしてから、画面ページで「再試行」を選んでください。

linux.notification.screenelementsmissingx11 = 画面の受け取りを開始できません: { $literal1 }に{ $elements }がありません。パッケージマネージャーで{ $literal1 }のgoodとbaseプラグインをインストールしてから、画面ページで「再試行」を選んでください。

linux.pair.abandon = ペアリングを最初からやり直しますか？

linux.pair.abandonbody = 最初からやり直すと、ここにある未完了のペアリングが消去されます。ジャーナルの新しいリンクが必要になります。

linux.pair.alreadypaired = このコンピューターはすでにペアリング済みです。現在のペアリングは変更されていません。

linux.pair.cancel = キャンセル

linux.pair.checking = 接続を確認しています…

linux.pair.cleared = このコンピューターの未完了のペアリングを消去しました。ジャーナルから新しいペアリングリンクを取得してください。

linux.pair.compare = 両方の絵とその色と角度、そして両方の単語を、ジャーナルのネットワーク画面にあるしるしと見比べてください。

linux.pair.connected = ジャーナルに接続済み

linux.pair.continue = 続ける

linux.pair.details = しるしの全体

linux.pair.disconnect = このコンピューターの接続を解除

linux.pair.disconnectbody = すでにジャーナルに届いたものは、ジャーナルに残ります。このコンピューターからは、これ以上何もジャーナルに入りません。まだ待機中のものは、次にペアリングするジャーナルに入ります。ジャーナルで外すまで、このコンピューターがジャーナルの一覧に残っている場合があります。

linux.pair.disconnectfailed = このコンピューターの接続の解除を完了できませんでした。solstoneアプリを再起動して、ペアリングを確認してください。

linux.pair.disconnectfirst = このコンピューターはすでにペアリング済みです。新しいジャーナルとペアリングするには、先にこのコンピューターの接続を解除してください。現在のペアリングは変更されていません。

linux.pair.disconnecttitle = このコンピューターの接続を解除しますか？

linux.pair.ended = このペアリングは終了しました

linux.pair.endedbody = ジャーナルに接続するには、このデバイスで新しくペアリングする必要があります。

linux.pair.incompatible = このコンピューターには、ここでは置き換えられない保存済みのペアリングがすでにあります。現在のペアリングは変更されていません。

linux.pair.incomplete = しるしには、両方の色、絵、角度と、そのあとに両方の単語が必要です。

linux.pair.insecurerelay = このリンクはHTTPSを使わないリレーのアドレスを使用しています。ジャーナルから新しいペアリングリンクを取得してください。

linux.pair.intact = 現在のペアリングは変更されていません。

linux.pair.interrupted = しるしを確認する前にペアリングが停止しました。ジャーナルから新しいリンクを開いてください。

linux.pair.invalid = このペアリングリンクは使えません。ジャーナルから新しいリンクを取得してください。

linux.pair.keep = この試行を残す

linux.pair.keeppaired = ペアリングを維持

linux.pair.link = 新しいリンクを使う

linux.pair.local = このコンピューターのジャーナルとペアリングしますか？

linux.pair.localcheck = ペアリングする前に、ジャーナルのネットワーク画面でしるしを確認してください。

linux.pair.localfail = このコンピューターのジャーナルを確認できませんでした。コンピューターの同じアカウントでジャーナルを開いて、もう一度お試しください。

linux.pair.localmismatch = このコンピューターのジャーナルは、ペアリングリンクと一致しません。ジャーナルからもう一度始めてください。

linux.pair.mismatch = しるしが一致しません。ジャーナルから新しいペアリングリンクを取得してください。

linux.pair.nothingtoclear = 消去する未完了のペアリングはありません。

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = あと1ステップ: ジャーナルのしるしを確認してください。{ $ws1 }{ $ws2 }ジャーナルのしるし: { $spoken }{ $ws1 }{ $ws1 }ジャーナルのネットワーク画面にも、これと同じしるしが表示されます。完全に一致するはずです。{ $ws1 }ジャーナルと一致していますか？ { $literal3 }または{ $literal4 }と入力してください:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = あと1ステップ: ジャーナルのしるしを確認してください。{ $ws1 }{ $ws2 }ジャーナルのしるし: 現在利用できません{ $ws1 }{ $ws1 }検証できませんでした。{ $ws1 }このコンピューターはジャーナルのしるしを割り出せなかったため、見比べるものがありません。リンクが自分のジャーナルのものだと確信できる場合にのみ、{ $literal3 }と入力してください。{ $ws1 }そのままペアリングするには{ $literal3 }、停止するには{ $literal4 }と入力してください:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = ペアリングをキャンセルしました。このコンピューターに残していたものは、このリンク経由でそのジャーナルに送られていません。準備ができたら、ジャーナルから新しいペアリングリンクを取得して、もう一度セットアップを実行してください。

linux.pair.pending = 進行状況はこのデバイスに残っています。ペアリングを完了するには、もう一度お試しください。

linux.pair.restart = ペアリングを最初からやり直す

linux.pair.retained = ペアリングは引き続きこのデバイスに残っています。ジャーナルが実行中であることを確認して、もう一度お試しください。

linux.pair.stopapp = このコマンドを実行する前にsolstoneアプリを停止し、実行したあとでもう一度起動してください。

linux.pair.storage = このコンピューターで、ペアリングの詳細の読み取りまたは保存ができませんでした。

linux.pair.terminal = ジャーナルのネットワーク画面にあるしるしの全体を入力してください。単語と数字だけを、順番どおりに、間に空白を入れて入力することもできます。

linux.pair.themarkwordsyougavedontmatchthejournalsma = 指定されたしるしの語がジャーナルのしるしと一致しないため、このコンピューターはペアリングされていません。このコンピューターに残していたものは、このリンク経由でそのジャーナルに送られていません。語を確認し、ジャーナルから新しいペアリングリンクを取得して、もう一度セットアップを実行してください。

linux.pair.thiscomputercouldntworkoutthejournalsmarks = このコンピューターはジャーナルのしるしを割り出せなかったため、指定された語を照合できません。このコンピューターはペアリングされておらず、残していたものは、このリンク経由でそのジャーナルに送られていません。自分で判断するには、ジャーナルから新しいペアリングリンクを取得し、ターミナルでセットアップを実行してください。

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = このコンピューターはジャーナルのしるしを割り出せなかったため、指定された語を照合できません。ジャーナルのしるしの確認を待っています。確認するまで、待機中のものはジャーナルに入りません。自分で判断するには、ターミナルで{ $literal1 }を実行してください。

linux.pair.unfinished = ペアリングは確認されていません

linux.pair.unknown = 接続を確認できませんでした

linux.pair.unreadable = ジャーナルのしるしを表示できませんでした。ペアリングする前に、もう一度お試しください。

linux.pair.whenyourereadyrunsolstonelinuxconfirm = 準備ができたら、次を実行してください: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = このしるしはジャーナルに表示されているものと一致しないと答えたため、このコンピューターはペアリングされていません。このコンピューターに残していたものは、このリンク経由でそのジャーナルに送られていません。間違ったリンクを貼り付けたか、何か問題がある可能性があります。ジャーナルから新しいペアリングリンクを取得してもう一度セットアップを実行するか、{ $literal1 }にメールで連絡してください。お手伝いします。

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = デスクトップに接続できず、必要なものを確認できませんでした

linux.panel.couldnotreachthesolstoneappx = solstoneアプリに接続できませんでした: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = このデスクトップに接続できず、必要なものを確認できませんでした。

linux.panel.donethepaneliconisinyourpanelnow = 完了しました。パネルアイコンがパネルに表示されています。

linux.panel.dontaskagain = 今後は確認しない

linux.panel.erroractivityhelperassetsdirectorynotfound = エラー: アクティビティヘルパーのアセットのディレクトリが見つかりません

linux.panel.errorfailedtocopygnomeactivityhelperx = エラー: { $literal1 }のアクティビティヘルパーのコピーに失敗しました: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = エラー: { $literal1 }のアクティビティヘルパーのコピーに失敗しました: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = エラー: { $source }にアクティビティヘルパーのアセットが見つかりません

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 }から認識できない応答がありました: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 }は拡張機能をインストールしましたが、オンにできませんでした

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 }は拡張機能を読み込まない設定になっているため、この方法ではパネルアイコンを元に戻せません

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = パネルアイコンを表示するには、{ $literal1 }に拡張機能が1つ必要です。一時停止と再開は、そのアイコンから行います。

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 }は拡張機能を受け入れましたが、パネルアイコンが表示されていません。どこまで進んだかを確認するには、{ $literal2 } doctorを実行してください。

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 }は拡張機能を受け入れましたが、パネルアイコンはまだ表示されていません。しばらく待ってから、次を実行してください: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 }に確認を求められます。パネルアイコンの拡張機能を追加するには、承諾してください。

linux.panel.gnomewouldnotturntheextensionon = { $literal1 }は拡張機能をオンにしませんでした

linux.panel.installedactivityhelperassetstouserdatadirect = アクティビティヘルパーのアセットを、アカウントのデータディレクトリにインストールしました。

linux.panel.logoutandbackinthenrunthisagain = ログアウトしてもう一度ログインしてから、これをもう一度実行してください。

linux.panel.nochangeyoucanrunthisagainanytime = 変更はありません。これは、いつでももう一度実行できます。

linux.panel.noinstalledappindicatorextensiontoturnon = オンにできる、インストール済みのAppIndicator拡張機能がありません

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = 注: デスクトップセッションで、拡張機能またはスクリプトを明示的にオンにする必要があります。

linux.panel.nothingherecansetupapanelicononthisdesktop = このデスクトップでパネルアイコンをセットアップできるものは、ここにはありません。

linux.panel.nothingtodo = 必要な操作はありません。

linux.panel.nothingtosetuphere = ここでセットアップするものはありません。

linux.panel.notnow = 今はしない

linux.panel.notrunning = solstoneアプリは実行されていないため、一時停止または再開するものはありません。

linux.panel.pausedforminutes = { $count ->
   *[other] { $count }分間、一時停止します。早めに再開するには、{ $literal1 } resumeを実行してください。
}

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = 一時停止しました。再開するときは、{ $literal1 } resumeを実行してください。

linux.panel.setitup = セットアップ

linux.panel.solstoneapp = solstoneアプリ

linux.panel.thedownloadedextensioncouldnotbeunpacked = ダウンロードした拡張機能を展開できませんでした

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = 拡張機能をダウンロードできませんでした。ネットワーク接続を確認してください

linux.panel.thegnomeextensionisalreadyonifthepanelicon = { $literal1 }の拡張機能はすでにオンです。パネルアイコンがまだ表示されない場合は、ログアウトしてもう一度ログインしてください。

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = { $literal1 }の拡張機能はインストール済みですが、オフになっています。これからオンにします。

linux.panel.thepaneliconextensionisinstalledbutgnomehas = パネルアイコンの拡張機能はインストール済みですが、{ $literal1 }がまだ認識していません。

linux.panel.thepaneliconextensionisinstalledlogoutandba = パネルアイコンの拡張機能はインストール済みです。ログアウトしてもう一度ログインしてから、もう一度{ $literal1 }を実行してください。

linux.panel.thepaneliconisalreadyavailableonthisdesktop = このデスクトップでは、パネルアイコンをすでに利用できます。

linux.panel.thepaneliconisnotsetupx = パネルアイコンはセットアップされていません: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = パネルアイコンの準備ができました。一時停止と再開は、パネルから行えるようになりました。

linux.panel.thesolstoneappisnotrunningsothereisnothing = solstoneアプリは実行されていないため、一時停止または再開するものはありません。

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = このデスクトップでは、拡張機能のインストールが許可されていません

linux.panelicon.resumed = 再開しました。

linux.pill.refusedwaitingcount = { $count ->
       *[other] もう一度ペアリング · { $count }件待機中
    }
linux.pill.syncingcount = { $count ->
       *[other] { $count }件を同期中
    }

linux.pill.syncinglinger = 同期中

linux.pill.waitingcount = { $count ->
       *[other] { $count }件待機中
    }

linux.pill.waitingunconfirmed = 同期待ち

linux.screenshots.bringcount = { $count ->
   *[other] スクリーンショットを{ $formatted }枚取り込む
}

linux.screenshots.missinggeneric = スクリーンショットのフォルダは、もうこのコンピューターにありません。

linux.screenshots.refusedcount = { $count ->
   *[other] スクリーンショット{ $formatted }枚は取り込めないため、フォルダに残ります。
}

linux.screenshots.total = { $count ->
   *[other] スクリーンショット{ $formatted }枚
}

linux.screenshots.unreadable = { $folder }を読み取れません。

linux.screenshots.unreadablecount = { $count ->
   *[other] スクリーンショット{ $formatted }枚を読み取れませんでした。
}

linux.screenshots.unreadablegeneric = スクリーンショットのフォルダを読み取れません。

linux.service.currentexecutablehasnoparentdirectory = 現在の実行ファイルに親ディレクトリがありません

linux.service.errorremovingxx = { $value1 }の削除中にエラーが発生しました: { $error }

linux.service.errorwritingservicefilesx = サービスファイルの書き込み中にエラーが発生しました: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = HOMEが設定されていないため、アカウントのサービスファイルの場所を特定できません

linux.service.invalidservicepid = サービスのPIDが無効です

linux.service.keepsrunningafterlogout = solstoneアプリは、ログアウトしたあとも動作を続け、このコンピューターの起動時に起動します。そのために、solstoneアプリはアカウントのlingeringをオンにしました。これにより、ほかのバックグラウンドサービスも動作を続けます。lingeringをオフにするには: { $literal1 }

linux.service.loginstartunchanged = 「ログイン時に開く」を変更できませんでした。
linux.service.loginstartunchangeddetail = 「ログイン時に開く」を変更できませんでした: { $error }。{ $literal1 }で確認するか、{ $literal2 }にアクセスしてください。

linux.service.removed = { $value1 }を削除しました

linux.service.servicepidunavailable = サービスのPIDを確認できません

linux.service.servicerestartfailedx = サービスの再起動に失敗しました: { $error }

linux.service.stopsafterlogout = solstoneアプリは、このコンピューターからログアウトすると停止し、再起動したあとはログインするまでオフのままです。動作を続けるには: { $literal1 }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = systemctlは{ $literal1 }.serviceを再起動できませんでした:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = systemctlが見つかりません

linux.service.systemctlstopfailed = systemctl stopに失敗しました

linux.service.warningcouldnotremoveerror = 警告: { $value1 }を削除できませんでした: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = 警告: 一部のブラウザの登録を削除できませんでした: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = 警告: 一部のブラウザの登録を書き込めませんでした: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = 警告: systemctl enable --nowに失敗しました。エラーを調べるには、'{ $literal1 }'を実行してください

linux.service.warningsystemctlenablenowfailedxrunsystemctl = 警告: systemctl enable --nowに失敗しました: { $error }。systemdを利用できるようになったら、'{ $literal1 }'を実行してください

linux.service.warningsystemctlstartfailedrunsystemctluserst = 警告: systemctl startに失敗しました。エラーを調べるには、'{ $literal1 }'を実行してください

linux.service.warningsystemctlstartfailedxrunsystemctluser = 警告: systemctl startに失敗しました: { $error }。systemdを利用できるようになったら、'{ $literal1 }'を実行してください

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = 警告: systemctl { $operation }に失敗しました。エラーを調べるには、'{ $literal1 } { $operation }'を実行してください

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = 警告: systemctl { $operation }に失敗しました: { $error }。systemdを利用できるようになったら、'{ $literal1 } { $operation }'を実行してください

linux.service.wrotex = { $value1 }を書き込みました

linux.shared.cli.versionlastknown = { $value1 } (最後に確認できたもの)

linux.shared.copy.connected = 接続済み

linux.shared.copy.status = 状態

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = ジャーナルのネットワーク画面にも、これと同じしるしが表示されます。完全に一致するはずです。

linux.shared.health.unknown = 不明

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = confirmは、ここではジャーナルのしるしについて尋ねられません。ターミナルで実行するか、--mark "word word"でしるしの2語を指定してください。

linux.shared.pair.couldntverify = 検証できませんでした。

linux.shared.pair.doesthismatchyourjournaltypeyesorno = ジャーナルと一致していますか？ { $literal1 }または{ $literal2 }と入力してください:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = { $literal1 }のように、ジャーナルのしるしの2語を指定してください。

linux.shared.pair.notpaired = ペアリングされていません。

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = setupは、ここではジャーナルのしるしについて尋ねられません。ターミナルで実行するか、--mark "word word"でしるしの2語を指定してください。

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = ジャーナルのネットワーク画面に表示されるしるしの2語。質問できるターミナルがない場合に必要

linux.shared.pair.typecontinuetopairanywayorcanceltostop = そのままペアリングするには{ $literal1 }、停止するには{ $literal2 }と入力してください:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = ジャーナルのしるしの確認を待っています。確認するまで、待機中のものはジャーナルに入りません。

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = ジャーナルのしるしはすでに確認済みです。必要な操作はありません。

linux.shared.tray.offline = オフライン

linux.sharedsources.also = ほかのデバイス

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = ほかの{ $count }台のデバイスから

linux.sharedsources.one = 別のデバイスから

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = アクティビティは引き続きオンです。

linux.shell.afternoon = こんにちは

linux.shell.amountsince = { $total }、{ $date }から

linux.shell.attention = 要確認

linux.shell.browserroomfull = 現在、ブラウザのページをこれ以上保存できる空きがありません。

linux.shell.browserunavailable = 現在、ブラウザのページの受け取りを開始できません。

linux.shell.checking = 確認しています…

linux.shell.evening = こんばんは

linux.shell.hourcount = { $count ->
       *[other] { $display }時間
    }

linux.shell.hoursago = { $count ->
       *[other] { $display }時間前
    }

linux.shell.intakeunreadable = これまでに受け取った量のデータを読み取れませんでした。

linux.shell.itemcount = { $count ->
       *[other] { $display }件
    }

linux.shell.lessthanminute = 1分未満

linux.shell.lessthanminuteleft = 一時停止中、残り1分未満

linux.shell.minutecount = { $count ->
       *[other] { $display }分
    }

linux.shell.minutesago = { $minutes }分前

linux.shell.month.april = 4月

linux.shell.month.august = 8月

linux.shell.month.december = 12月

linux.shell.month.february = 2月

linux.shell.month.january = 1月

linux.shell.month.july = 7月

linux.shell.month.june = 6月

linux.shell.month.march = 3月

linux.shell.month.may = 5月

linux.shell.month.november = 11月

linux.shell.month.october = 10月

linux.shell.month.september = 9月

linux.shell.monthday = { $month }{ $day }日

linux.shell.monthdayyear = { $year }年{ $month }{ $day }日

linux.shell.morning = おはようございます

linux.shell.notecount = { $count ->
       *[other] メモ{ $display }件
    }

linux.shell.pagecount = { $count ->
       *[other] { $display }ページ
    }

linux.shell.pauseminutesleft = { $count ->
   *[other] 一時停止中、残り{ $count }分
}

linux.shell.readytosetup = セットアップできます

linux.shell.screenactivityfailed = デスクトップのアクティビティを保存できませんでした。

linux.shell.screenmissingplugin = { $literal1 }のプラグインがありません。

linux.shell.screensharingnotallowed = 画面の共有が許可されませんでした。

linux.shell.screenshotcount = { $count ->
       *[other] スクリーンショット{ $display }枚
    }

linux.shell.screenstartfailed = 画面の受け取りを開始できませんでした。

linux.shell.settingup = セットアップ中

linux.shell.terminalrestarting = ターミナルの受け取りを続けられませんでした。

linux.shell.terminaltmuxmissing = { $literal1 }が見つかりませんでした。

linux.shell.terminalunavailable = 現在、ターミナルのセッションの受け取りを開始できません。

linux.shell.terminalwaitinglegacy = solstone for { $literal1 }がまだインストールされています。

linux.shell.tileneedsattention = { $source }の確認が必要です

linux.shell.untilresume = 再開するまで一時停止中

linux.shell.withactivity = アクティビティを含む

linux.shell.withaudio = 音声を含む

linux.shell.withaudioactivity = 音声とアクティビティを含む

linux.shell.yesterday = 昨日

linux.state.stoppedbyanerrorrestarting = エラーで停止、再起動中

linux.state.terminalisoff = ターミナルはオフです

linux.state.terminalrunning = 実行中

linux.state.tmuxnotfound = { $literal1 }が見つかりません

linux.state.waitingsolstonefortmuxisstillinstalled = 待機中: solstone for { $literal1 }がまだインストールされています。移行するには、アプリでターミナルをオンにするか、`{ $literal2 } terminal on`を実行してください

linux.status.browsernobrowserconnected = ブラウザ: 接続済みのブラウザはありません

linux.status.browserthesolstoneappisnotrunning = ブラウザ: solstoneアプリは実行されていません

linux.status.heldoldestdays = { $count ->
   *[other] 最も古いものは{ $count }日前
}

linux.status.heldsegments = { $count ->
   *[other] 保留中: 未送信の区間{ $count }個
}

linux.status.heldsummary = { $held }、{ $oldest }

linux.status.pausedsononewpagesaretaken = { $ws1 }一時停止中のため、新しいページは受け取りません

linux.status.theroomforbrowserpagesonthis = { $ws1 }このコンピューターで、ブラウザのページ用の容量がいっぱいのため、一部がジャーナルに入るまで新しいページは受け取りません

linux.sync.checkingjournal = ジャーナルを確認しています…

linux.sync.checkingx = { $day }を確認しています…

linux.sync.probefailednextinxs = { $count ->
   *[other] 接続テストに失敗、次は{ $count }秒後
}

linux.sync.probingjournal = ジャーナルへの接続をテストしています…

linux.sync.syncing = 同期しています…

linux.sync.uploadingx = { $segment-key }をアップロードしています

linux.sync.xsuntilprobe = { $count ->
   *[other] 接続テストまで{ $count }秒
}

linux.synchealth.ifyourecentlyresetjournal = 最近ジャーナルをリセットした場合は、このデバイスをもう一度ペアリングしてください。

linux.synchealth.thisislesscertainthan = 直接の接続に比べると、確実ではありません。

linux.technical.heldnote = このコンピューターで保留中の項目は、届けられなかったか、完了できなかったものです。受け付けられなかった項目は、アプリが自動でもう一度試します。残しておきたくない場合にだけ、ここで項目を削除してください。

linux.technical.removeconfirm = この保留中の項目を、このコンピューターから削除しますか？ この操作は元に戻せません。

linux.technical.removefailed = 現在、その項目を削除できません。しばらくしてから、もう一度お試しください。

linux.technical.removing = 削除中…

linux.terminal.control.bringold = 待機中のものを移行中

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation }solstoneアプリは実行されていません。この変更は、起動したときに有効になります。

linux.terminal.control.couldnotmovesolstonetmux = solstone for { $literal1 }を移行できませんでした: { $error }

linux.terminal.control.couldnotreachsolstoneapp = solstoneアプリに接続できませんでした: { $error }

linux.terminal.control.couldnotrecordmoveyet = 移行記録をまだ保存できませんでした: { $error }

linux.terminal.control.couldnotsavethaterror = 保存できませんでした: { $error }

linux.terminal.control.couldntusefolder = { $ws1 }{ $folder }を使えませんでした: 中に読み取れないものがありました
linux.terminal.control.couldntusefoldererror = { $ws1 }{ $folder }を使えませんでした: { $error } (詳細: { $record }、ヘルプ: { $literal1 })

linux.terminal.control.finishing = 最終処理中

linux.terminal.control.ignoredsettingkey = { $ws1 }無視した設定: { $key }

linux.terminal.control.isoff = ターミナルはオフです。

linux.terminal.control.ison = ターミナルはオンです。

linux.terminal.control.morethanoneoldpairing = { $ws1 }以前のペアリングが複数あります: { $value1 }

linux.terminal.control.moving = solstone for tmuxを移行しています。

linux.terminal.control.movingsolstonetmuxneedsok = solstone for { $literal1 }の移行には、了承が必要です。ターミナルでこれを実行するか、`terminal adopt-{ $literal1 }`に--yesを付けてください。

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }solstone for { $literal2 }を移行中: { $phase }

linux.terminal.control.newterminalhistory = { $ws1 }新しいターミナルの履歴はここから始まり、すでにジャーナルにあるものは残ります

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }新しいターミナルの履歴はここから始まり、すでにジャーナルにあるものは残ります ({ $reason })

linux.terminal.control.nosolstonetmuxmove = 移行するsolstone for { $literal1 }はありません。

linux.terminal.control.oldsegmentsheldcount = { $count ->
   *[other] { $ws1 }保留中の以前の区間{ $count }個
}

linux.terminal.control.problem = { $ws1 }問題: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = solstone for { $literal1 }の移行記録を読み取れません: { $value1 }。削除せずに、サポートにお問い合わせください。

linux.terminal.control.screenaudiorestartappafter = 画面と音声: ここでデスクトップにログインしてから、アプリを再起動してください

linux.terminal.control.screenisoff = 画面、音声、デスクトップのアクティビティはオフです。

linux.terminal.control.screenison = 画面、音声、デスクトップのアクティビティはオンです。

linux.terminal.control.screenoffstatus = 画面、音声、デスクトップのアクティビティ: オフ

linux.terminal.control.segmentsheldcount = { $count ->
   *[other] { $ws1 }保留中の区間{ $count }個
}

linux.terminal.control.segmentsunfinishedcount = { $count ->
   *[other] { $ws1 }未完了の区間{ $count }個が、ターミナルの受け取りの再開を待っています
}

linux.terminal.control.segmentswaitingcount = { $count ->
   *[other] { $ws1 }区間{ $count }個がアップロードを待っています
}

linux.terminal.control.solstoneappdidnotanswer = solstoneアプリから時間内に応答がありませんでした。しばらくしてから、もう一度お試しください

linux.terminal.control.solstoneappdidnotanswer2 = solstoneアプリから応答がなかったため、何も変更されませんでした。しばらくしてから、もう一度お試しください。

linux.terminal.control.solstoneappisstartingtry = solstoneアプリは起動中です。しばらくしてから、もう一度お試しください。

linux.terminal.control.solstoneappisstillmoving = solstoneアプリは、まだsolstone for { $literal1 }を移行しています。移行は自動で完了します。

linux.terminal.control.solstoneappneedsrestartingbefore = solstone for { $literal1 }を移行する前に、solstoneアプリを再起動する必要があります。

linux.terminal.control.solstonetmuxhasalreadymoved = solstone for { $literal1 }はすでに移行済みです。

linux.terminal.control.solstonetmuxhasmoved = solstone for { $literal1 }を移行しました。

linux.terminal.control.solstonetmuxhasmovedsolstone = solstone for { $literal1 }を移行しました。残りの処理は、solstoneアプリが起動したときに完了させます。

linux.terminal.control.solstonetmuxisstillinstalled = solstone for { $literal1 }がまだこのコンピューターにインストールされているため、今のところターミナルはオフのままです

linux.terminal.control.stopold = 以前のアプリを停止中

linux.terminal.control.thismovessolstonetmuxinto = solstone for { $literal1 }をこのアプリに移行します。移行元は停止し、この先ずっと動きません。移行元で待機中のものは、このアプリを通じてジャーナルに入り、入れられないものはこのコンピューターに残ります。このアプリがまだペアリングされていない場合は、solstone for { $literal1 }が使っているジャーナルとペアリングします。今すぐ移行しますか？ [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.tmuxsegmentscount = { $count ->
   *[other] { $ws1 }solstone for { $literal2 }の区間{ $count }個がアップロードを待っています
}

linux.terminal.control.waitinganswer = { $ws1 }待機中: { $answer }

linux.terminal.malformedcommand = コマンドの形式が正しくありません

linux.terminal.reason.differentjournal = 以前のアプリは別のジャーナルを使っていました

linux.terminal.reason.forbidden = ジャーナルが許可しませんでした

linux.terminal.reason.httpstatus = ジャーナルがエラーを返しました
linux.terminal.reason.httpstatuscode = ジャーナルがエラー{ $code }を返しました

linux.terminal.reason.journaltooold = ジャーナルのバージョンが古すぎます

linux.terminal.reason.journalunreachable = ジャーナルに接続できません

linux.terminal.reason.nooldpairing = 以前のペアリングはありませんでした

linux.terminal.reason.operationconflict = 2つのリクエストが競合しています

linux.terminal.reason.other = もう一度試します

linux.terminal.reason.paireddevicenotfound = 以前のペアリングが見つかりませんでした

linux.terminal.reason.protocolunsupported = ジャーナルのアップデートが必要です

linux.terminal.reason.replayforbidden = そのリクエストはすでに使われていました

linux.terminal.reason.requestinvalid = リクエストが受け付けられませんでした

linux.terminal.reason.selfreplacement = 以前のアプリも同じペアリングを使っています

linux.terminal.reason.targetconflict = 以前のペアリングは、すでに置き換えられていました

linux.terminal.reason.twooldpairings = 以前のペアリングが複数見つかりました
linux.terminal.reason.unknowncode = 不明な理由 ({ $code })

linux.terminal.state.stoppedbyerrorrestartingerror = エラーで停止、再起動中: { $error }

linux.terminal.state.stoppedbyitself = エンジンが予期せず停止しました

linux.terminal.takeover.couldnotremoveerror = { $value1 }を削除できませんでした: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 }はsolstone for { $literal1 }のサービスではないため、何も変更されていません。

linux.terminal.takeover.stillrunning = solstone for { $literal1 }がまだ実行中です。

linux.terminal.takeover.stillstopping = solstone for { $literal1 }は、まだ停止の途中です。

linux.terminal.takeover.wouldnotstop = solstone for { $literal1 }が停止しませんでした。

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = ターミナルの設定を保存できませんでした: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = ターミナルをオンにできませんでした: { $error }

linux.terminal.warning = 警告: { $detail }

linux.tile.manage = タイルページで管理

linux.tile.moreoptions = その他のオプション

linux.tile.notice.busy = ジャーナルで開いているタイルが多すぎます。使っていないタイルを閉じるか、しばらくしてからお試しください。

linux.tile.notice.cantopenhere = このコンピューターではタイルを開けません。

linux.tile.notice.closed = このタイルは閉じました。まだホームにある場合は、もう一度ホームから開いてください。

linux.tile.notice.offline = 現在ジャーナルに接続できません。このタイルを開くには再接続してください。

linux.tile.reload = 再読み込み

linux.tile.reloadtile = タイルを再読み込み

linux.tile.unpin = ホームから外す

linux.ui.terminalterminalstatus = ターミナル: { $terminal-status }

linux.welcome.alert = ジャーナルからアラートを受け取るには、ジャーナルを接続してください。

linux.welcome.another = 別のコンピューターを使う

linux.welcome.back = ‹ 戻る

linux.welcome.begin = 記憶を始める

linux.welcome.confirm = 確認すると、待機中の記憶がこのジャーナルに入ります。

linux.welcome.connect = ジャーナルを接続

linux.welcome.connectsubmit = 接続

linux.welcome.create = ジャーナルを作成

linux.welcome.demodevices = デバイス

linux.welcome.demonetwork = ネットワーク

linux.welcome.demopair = デバイスをペアリング

linux.welcome.existing = ジャーナルをすでに持っています

linux.welcome.find = ジャーナルが動いているコンピューターか、すでにジャーナルとペアリング済みのデバイスで、ジャーナルのダッシュボードを開いてください。スマートフォンでは、「その他」から始めます。ネットワーク画面でデバイスまでスクロールし、「デバイスをペアリング」を選びます。

linux.welcome.here = このデバイス上

linux.welcome.intro = 今すぐ始められます。記憶は、ジャーナルを接続するまでこのデバイスで待機します。

linux.welcome.legendbook = ジャーナル内

linux.welcome.legenddevice = このデバイス上

linux.welcome.legendplay = アニメーションをもう一度再生

linux.welcome.linux = linux

linux.welcome.local = 記憶は、ジャーナルを接続するまでこのデバイスで待機します。

linux.welcome.mac = mac

linux.welcome.range = 先にジャーナルを接続すると、どこまでさかのぼるかを選ぶのは1回だけで済みます。

linux.welcome.save = このデバイスは選択を保存できませんでした。もう一度お試しください。
linux.welcome.saveretrying = このデバイスは、まだ選択を保存できていません。選択はsolstoneアプリが動いている間は有効で、solstoneアプリが保存を引き続き試みます。

linux.welcome.service = ペアリングリンクを使うには、ホームからsolstoneアプリを起動してください。

linux.welcome.some = このデバイスで待機中の記憶があります。

linux.welcome.startingdetail = ペアリングリンクを貼り付けられるように、solstoneアプリを起動しています。

linux.welcome.title = solstoneへようこそ。

linux.welcome.unknown = このデバイスは、まだ全体の件数を表示できません。

linux.welcome.waiting = { $count ->
   *[other] { $formatted }件の記憶が待機中
}

linux.welcome.where = 場所を見る

linux.welcome.windows = windows

linux.window.addmore = さらに追加

linux.window.allcaughtup = すべて最新です

linux.window.audioactivityonly = 画面で「アクティビティのみ」をオフにし、設定を保存してから、アプリを再起動してください。

linux.window.audiobreath = solstoneアプリは、画面の受け取りがオフのときも、ジャーナルのために音を受け取ります。

linux.window.audioinputs = マイクとコンピューターの音

linux.window.audiounavailable = サウンドの設定を確認してから、音声をオフにして、もう一度オンにしてください。

linux.window.available = 利用できます

linux.window.brightharbor = bright · harbor

linux.window.browserdiscard = 待機中のブラウザのページを破棄

linux.window.browserdiscardcommit = ページを破棄

linux.window.browserdiscardconfirm = まだジャーナルに入るのを待っているブラウザのページは、このコンピューターから削除されます。

linux.window.browserdiscarded = 破棄済み

linux.window.browserdiscardfailed = 破棄を完了できませんでした。残りはまだこのコンピューターにあります。

linux.window.browserroomfull = このコンピューターで、ブラウザのページ用の容量がいっぱいです。待機中のページがジャーナルに入るか、待機中のページを破棄するまで、新しいページは入りません。

linux.window.browsers = ブラウザ

linux.window.browsersbreath = 許可したサイトでは、solstoneの拡張機能がページのテキストとおおまかなレイアウトを受け取り、そのすべてがジャーナルに入ります。

linux.window.browsersgap = ページは、solstoneの拡張機能から入ります。拡張機能のスイッチは、ここにはありません。

linux.window.cancel = キャンセル

linux.window.checkingyourjournal = ジャーナルを確認しています。

linux.window.choosefiles = ファイルを選択…

linux.window.choosenewdownloadname = 既存のファイルを残すには、新しい名前を選んでください

linux.window.close = 閉じる

linux.window.connectajournal = ジャーナルを接続

linux.window.connected = 接続済み

linux.window.connection = 接続

linux.window.everythinginyourjournal = すべてジャーナルに入っています

linux.window.exitfullscreen = 全画面表示を終了

linux.window.files = ファイル

linux.window.foregroundtitleurlidle = { $route }; フォアグラウンド { $foreground }; タイトル { $title }; URL { $url }; 操作なし { $idle }

linux.window.goesalongwithit = 一緒に入るもの

linux.window.help = ヘルプ

linux.window.home = ‹ ホーム

linux.window.home.vcb176487 = ホーム

linux.window.import = インポート

linux.window.keptonthiscomputer = このコンピューターに残しているもの

linux.window.kilobytes = { $size } KB

linux.window.keptpartial = { $size }（一部のみ計測）

linux.window.lastreached = 最終接続

linux.window.lasttakenin = 最終受け取り

linux.window.leftout = 含めないもの

linux.window.megabytes = { $size } MB

linux.window.nothingwaitingtosync = 同期を待っているものはありません

linux.window.nothingyet = まだありません

linux.window.notpaired = 未ペアリング

linux.window.obsidian = { $literal1 }

linux.window.offsub = いつでもオンにできます。

linux.window.ok = OK

linux.window.onthisdevice = このデバイス上

linux.window.pause = 一時停止 ▾

linux.window.recent = 最近

linux.window.remove = 外す

linux.window.remove.vf022f0fa = { $value1 }を外しますか？

linux.window.resume = 再開

linux.window.screen = 画面

linux.window.screenactivityfailed = デスクトップのアクティビティをこのコンピューターに保存できませんでした。空き容量を確認してから、「再試行」を選んでください。

linux.window.screenaudioandactivitystillon = 音声とアクティビティは引き続きオンです。

linux.window.screenaudiostillon = 音声は引き続きオンです。

linux.window.screenbreath = solstoneアプリは、画面に表示されているものをジャーナルのために受け取ります。下でオフにしない限り、デスクトップのアクティビティも画面の受け取りと一緒に始まります。

linux.window.screenloginunavailable = どのセッションが手前にあるかを確認できません。

linux.window.screenloginunavailabledetail = どのセッションが手前にあるかを確認できません。{ $literal1 }が実行中であることを確認してから、「再試行」を選んでください。

linux.window.screenmissingelements = 画面の受け取りを開始できません: { $literal1 }に{ $elements }がありません。パッケージマネージャーで{ $literal1 }の{ $literal2 }、good、baseプラグインをインストールしてから、「再試行」を選んでください。

linux.window.screenmissingelementsx11 = 画面の受け取りを開始できません: { $literal1 }に{ $elements }がありません。パッケージマネージャーで{ $literal1 }のgoodとbaseプラグインをインストールしてから、「再試行」を選んでください。

linux.window.screenretrying = 最初の試行では、画面の受け取りが始まりませんでした。まもなく、もう一度試します。

linux.window.screensharingnotallowed = 画面の共有が許可されませんでした。画面を共有するには「再試行」を選び、デスクトップのアクティビティを停止するには画面の受け取りをオフにしてください。

linux.window.screensound = 音に含まれるのは、マイクと、このコンピューターで再生される音です。一方が利用できない場合も、もう一方は入ります。

linux.window.screenstartfailed = 画面の受け取りを開始できませんでした。

linux.window.screenunreachable = デスクトップに接続できません。

linux.window.screenunreachabledetail = デスクトップセッションに接続できません。「再試行」を選ぶか、ログアウトしてもう一度ログインしてください。

linux.window.screenwaiting = 画面の受け取りの開始を待っています。

linux.window.sidebar = サイドバー

linux.window.sofar = これまで

linux.window.somethingyouwereaddingdidntfinish = 追加中だったものの保存が完了しませんでした。もう一度追加してください。

linux.window.sources = ソース

linux.window.startatlogin = ログイン時に開く

linux.window.startsatlogin = このコンピューターにログインすると、solstoneアプリが起動します。

linux.window.status = 状態

linux.window.status.vaff1290e = ‹ 状態

linux.window.takeoutphotos.action.addmissingparts = 足りないパートを追加…

linux.window.takeoutphotos.action.addmoreparts = さらにパートを追加…

linux.window.takeoutphotos.action.cancel = キャンセル

linux.window.takeoutphotos.action.cancelimport = インポートをキャンセル

linux.window.takeoutphotos.action.cancelscan = スキャンをキャンセル

linux.window.takeoutphotos.action.chooseanotherfolder = 別のフォルダを選択…

linux.window.takeoutphotos.action.choosearchives = アーカイブのパートを選択…

linux.window.takeoutphotos.action.chooseexporttoresume = 再開するエクスポートを選択…

linux.window.takeoutphotos.action.choosefolder = 展開済みのフォルダを選択…

linux.window.takeoutphotos.action.close = 閉じる

linux.window.takeoutphotos.action.dismiss = 閉じる

linux.window.takeoutphotos.action.done = 完了

linux.window.takeoutphotos.action.locateexport = エクスポートの場所を指定…

linux.window.takeoutphotos.action.openreview = ジャーナルで確認

linux.window.takeoutphotos.action.openupdates = アップデートを開く

linux.window.takeoutphotos.action.remove = 外す

linux.window.takeoutphotos.action.removea11y = 選択から{ $name }を外す

linux.window.takeoutphotos.action.rescantoresume = 再スキャンして再開

linux.window.takeoutphotos.action.scanagain = もう一度スキャン

linux.window.takeoutphotos.action.scanexport = エクスポートをスキャン

linux.window.takeoutphotos.action.startfreshscan = 新しくスキャンを開始

linux.window.takeoutphotos.action.stophere = ここで停止

linux.window.takeoutphotos.action.tryagain = 再試行

linux.window.takeoutphotos.action.viewinjournal = ジャーナルで表示

linux.window.takeoutphotos.availability.featuredisabled = Google Takeoutの写真のスキャンは、このビルドではまだ準備ができていません。エクスポートはそのまま残り、コピーされません。

linux.window.takeoutphotos.availability.markunconfirmed = Google Takeoutのエクスポートをスキャンする前に、ジャーナルのしるしを確認してください。確認するまで、ジャーナルには何も送られません。

linux.window.takeoutphotos.availability.offline = 現在ジャーナルに接続できません。思い出に残る写真のうちどれを取り込むかを選ぶため、solstoneアプリにはジャーナルが必要です。接続してから、もう一度お試しください。

linux.window.takeoutphotos.availability.serviceunavailable = 現在、Google Takeoutの写真のスキャンは利用できません。エクスポートはそのまま残り、コピーされません。

linux.window.takeoutphotos.availability.unpaired = Google Takeoutの写真をインポートするには、ジャーナルを接続してください。思い出に残る写真のうちどれを取り込むかは、ジャーナルが選びます。

linux.window.takeoutphotos.cancelconfirm.heading = 写真の取り込みを停止しますか？

linux.window.takeoutphotos.cancelconfirm.keepgoing = 続ける

linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
   *[other] 写真{ $display }枚はすでにジャーナルの写真と一致していて、関連付けられたままになります。
}

linux.window.takeoutphotos.cancelconfirm.received = { $count ->
   *[other] 写真{ $display }枚はすでにジャーナルに届いていて、そのまま残ります。このインポートの確認や、写真の個別の削除は、ジャーナルでできます。
}

linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
   *[other] 残りの写真{ $display }枚は取り込まれません。
}

linux.window.takeoutphotos.cancelconfirm.stop = 写真の取り込みを停止

linux.window.takeoutphotos.cancelconfirm.untouched = エクスポートには手を加えません。

linux.window.takeoutphotos.cancelled.bodynone = ジャーナルには何も追加されませんでした。エクスポートはそのまま残ります。

linux.window.takeoutphotos.cancelled.heading = インポートをキャンセルしました

linux.window.takeoutphotos.cancelled.nomore = これ以上の写真は取り込まれません。エクスポートはそのまま残ります。

linux.window.takeoutphotos.cancelled.received = { $count ->
   *[other] すでに届いた写真{ $display }枚は、ジャーナルに残ります。
}

linux.window.takeoutphotos.cancelled.stoppedheading = インポートが停止しました

linux.window.takeoutphotos.completed.availability = { $count ->
   *[other] ジャーナルが残す写真は、ジャーナルが説明を付けると、撮影された日に表示されます。
}

linux.window.takeoutphotos.completed.localdups = { $count ->
   *[other] このエクスポート内の重複コピー{ $display }枚を、ローカルでまとめました。
}

linux.window.takeoutphotos.completed.maincopyplain = エクスポートはそのまま主なコピーとして残ります。

linux.window.takeoutphotos.completed.maincopyreceived = エクスポートはそのまま主なコピーとして残ります。このインポートの確認や、写真の個別の削除は、ジャーナルでできます。

linux.window.takeoutphotos.completed.matched.allbody = { $count ->
   *[other] 選んだ写真{ $display }枚はすべて、すでにジャーナルにある写真と一致し、別のコピーを追加せずに関連付けられました。
}

linux.window.takeoutphotos.completed.matched.heading = Google Takeoutの写真が一致しました

linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
   *[other] 選んだ写真のうち{ $display }枚がすでにジャーナルにある写真と一致し、別のコピーを追加せずに関連付けられました。
}

linux.window.takeoutphotos.completed.otherleftout = { $count ->
   *[other] 選んだ写真のうち、ほかの{ $display }枚は、以前ジャーナルで除外されていたため、今回も除外されました。
}

linux.window.takeoutphotos.completed.othermatched = { $count ->
   *[other] 選んだ写真のうち、ほかの{ $display }枚は、すでにジャーナルにある写真と一致し、別のコピーを追加せずに関連付けられました。
}

linux.window.takeoutphotos.completed.othersuppressed = { $count ->
   *[other] 選んだ写真のうち、ほかの{ $display }枚は、以前ジャーナルから外されていたため、今回も除外されました。
}

linux.window.takeoutphotos.completed.received.heading = Google Takeoutの写真を受け取りました

linux.window.takeoutphotos.completed.received.plain = { $count ->
   *[other] 写真{ $display }枚がジャーナルに届きました。
}

linux.window.takeoutphotos.completed.received.single = { $count ->
   *[other] 写真{ $display }枚がジャーナルに届きました（{ $date }）。
}

linux.window.takeoutphotos.completed.received.span = 写真{ $display }枚がジャーナルに届きました（{ $earliest }～{ $latest }）。

linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
   *[other] 選んだ写真{ $display }枚はすべて、以前ジャーナルで除外されていたため、今回も除外されました。
}

linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
   *[other] 選んだ写真{ $display }枚はすべて、以前ジャーナルから外されていたため、今回も除外されました。
}

linux.window.takeoutphotos.completed.stayedout.heading = 新しく追加された写真はありません

linux.window.takeoutphotos.destination = 取り込み先

linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
   *[other] 以前ジャーナルで除外された写真{ $display }枚（今回も除外）
}

linux.window.takeoutphotos.details.linked = { $count ->
   *[other] すでにジャーナルにある写真と一致した{ $display }枚（関連付け済み）
}

linux.window.takeoutphotos.details.localdups = { $count ->
   *[other] エクスポート内でまとめた重複コピー{ $display }枚
}

linux.window.takeoutphotos.details.otherleftout = { $count ->
   *[other] そのほかに除外された項目{ $display }件
}

linux.window.takeoutphotos.details.summary = インポートの詳細

linux.window.takeoutphotos.details.suppressed = { $count ->
   *[other] 以前ジャーナルから外された写真{ $display }枚（今回も除外）
}

linux.window.takeoutphotos.details.unreadable = { $count ->
   *[other] 読み取れない項目{ $display }件をスキップ
}

linux.window.takeoutphotos.details.unsupported = { $count ->
   *[other] 対応していない形式の写真{ $display }枚をスキップ
}

linux.window.takeoutphotos.discovery.a11y.scanphotos = { $name }の写真を確認してスキャン

linux.window.takeoutphotos.discovery.action.scanphotos = 写真をスキャン…

linux.window.takeoutphotos.discovery.guarantee = 元の場所のままスキャンします。アーカイブ全体はコピーされず、思い出に残る写真だけが入り、エクスポートは主なコピーのままです。

linux.window.takeoutphotos.discovery.kindphotos = Google フォトのエクスポートの可能性

linux.window.takeoutphotos.discovery.kindphotosmixedexport = Google フォトのエクスポートの可能性 · 混在エクスポート

linux.window.takeoutphotos.discovery.kindphotosmixedzip = Google フォトのエクスポートの可能性 · 混在ZIP

linux.window.takeoutphotos.discovery.mixedcaveat = このエクスポートに含まれる、ほかのGoogle Takeout製品は、ここではインポートされません。対応しているほかのGoogle Takeout製品を取り込むには、Google フォトを含まない別のエクスポートをリクエストしてください。

linux.window.takeoutphotos.discovery.reasonphotos = ZIPのファイル一覧が、Google フォトに一致しています。

linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
   *[other] パート{ $display }個で、ZIPのファイル一覧がGoogle フォトに一致しています。
}

linux.window.takeoutphotos.empty.noeligible.body = solstoneアプリは、このエクスポートの中に、確認の対象になるJPEGまたはPNGの写真を見つけられませんでした。エクスポートには手を加えません。

linux.window.takeoutphotos.empty.noeligible.heading = 確認の対象になる写真がありません

linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
   *[other] 確認した写真{ $display }枚の中に、思い出に残る写真はありませんでした。エクスポートには手を加えません。
}

linux.window.takeoutphotos.empty.nomemorable.heading = 取り込む思い出に残る写真はありません

linux.window.takeoutphotos.empty.nophotos.body = solstoneアプリは、このエクスポートの中に、確認する写真ファイルを見つけられませんでした。エクスポートには手を加えません。

linux.window.takeoutphotos.empty.nophotos.heading = 確認する写真が見つかりませんでした

linux.window.takeoutphotos.failed.archive.body = アーカイブのパートの1つ以上が、破損しているか不完全なようです。該当するパートをダウンロードし直すか、Google Takeoutで新しいエクスポートをリクエストして、もう一度お試しください。何もコピーされていません。

linux.window.takeoutphotos.failed.archive.bodypartial = アーカイブのパートの1つ以上が、破損しているか不完全なようです。該当するパートをダウンロードし直すか、Google Takeoutで新しいエクスポートをリクエストしてから、再スキャンして残りの写真を取り込んでください。エクスポートはそのまま残ります。

linux.window.takeoutphotos.failed.archive.heading = このアーカイブを読み取れませんでした

linux.window.takeoutphotos.failed.encrypted.body = solstoneアプリは、パスワードで保護されたアーカイブをスキャンできません。先に展開して、代わりにそのフォルダを選択してください。何もコピーされていません。

linux.window.takeoutphotos.failed.encrypted.heading = 暗号化されたアーカイブを読み取れませんでした

linux.window.takeoutphotos.failed.folder.body = solstoneアプリは、このフォルダの読み取りを完了できませんでした。ショートカット、エイリアス、クラウド上のみのファイルがなく、読み取れるローカルファイルが入っていることを確認して、もう一度お試しください。何もコピーされていません。

linux.window.takeoutphotos.failed.folder.bodypartial = solstoneアプリは、このフォルダの読み取りを完了できませんでした。ショートカット、エイリアス、クラウド上のみのファイルがなく、読み取れるローカルファイルが入っていることを確認してから、再スキャンして残りの写真を取り込んでください。エクスポートはそのまま残ります。

linux.window.takeoutphotos.failed.folder.heading = このエクスポートのフォルダを読み取れませんでした

linux.window.takeoutphotos.failed.generic.body = インポートが完了する前に問題が発生しました。エクスポートはそのまま残り、コピーされません。

linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } エクスポートはそのまま残り、コピーされません。

linux.window.takeoutphotos.failed.generic.bodypartial = インポートが完了する前に問題が発生しました。エクスポートはそのまま残ります。

linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } エクスポートはそのまま残ります。

linux.window.takeoutphotos.failed.generic.heading = Google Takeoutの写真のインポートを完了できませんでした

linux.window.takeoutphotos.failed.limit.body = このエクスポートのファイル数またはデータ量は、元の場所のままで行う1回のインポートの上限を超えています。番号付きのパートを省くのではなく、Google Takeoutで範囲を絞った完全なエクスポートをリクエストしてください。何もコピーされていません。

linux.window.takeoutphotos.failed.limit.bodypartial = このエクスポートは、元の場所のままで行う1回のインポートの上限を超えました。番号付きのパートを省くのではなく、Google Takeoutで範囲を絞った完全なエクスポートをリクエストしてください。エクスポートはそのまま残ります。

linux.window.takeoutphotos.failed.limit.heading = エクスポートが大きすぎて一度にインポートできません

linux.window.takeoutphotos.failed.limittgz.body = このTGZのエクスポートは、TGZのインポートの上限を超えました。先に展開してそのフォルダを選ぶか、Google TakeoutでZIPまたは範囲を絞った完全なエクスポートをリクエストしてください。何もコピーされていません。

linux.window.takeoutphotos.failed.limittgz.bodypartial = このTGZのエクスポートは、TGZのインポートの上限を超えました。残りの写真を取り込むには、先に展開してそのフォルダを選ぶか、Google TakeoutでZIPまたは範囲を絞った完全なエクスポートをリクエストしてください。エクスポートはそのまま残ります。

linux.window.takeoutphotos.failed.limittgz.heading = エクスポートが大きすぎてTGZとしてインポートできません

linux.window.takeoutphotos.failed.space.body = ジャーナルのある場所の空き容量を増やしてから、もう一度始めてください。エクスポートはそのまま残ります。

linux.window.takeoutphotos.failed.space.bodypartial = ジャーナルのある場所の空き容量を増やしてから、変更していないエクスポートを再スキャンして、残りを取り込んでください。エクスポートはそのまま残ります。

linux.window.takeoutphotos.failed.space.heading = ジャーナルのための空き容量が足りません

linux.window.takeoutphotos.heading = Google Takeoutの写真

linux.window.takeoutphotos.how.b1 = solstoneアプリは、ZIPまたはTGZのパートか、展開済みのエクスポートフォルダから、写真の日付、場所、お気に入り、そして項目がスクリーンショットか、共有されたものか、ゴミ箱にあるものかを、ローカルで読み取ります。

linux.window.takeoutphotos.how.b2 = ジャーナルは、それらの詳細だけをもとに、思い出に残る写真のうちどれを日々に加えるかを選びます。ファイルのパス、ファイル名、アルバム名、人物の一覧は、このコンピューターに残ります。

linux.window.takeoutphotos.how.b3 = 確認するまで、写真の画像がジャーナルに入ることはありません。確認したあとも、入るのは選んだ写真の小さなコピーだけです。

linux.window.takeoutphotos.how.b4 = 共有された写真は、お気に入りに登録したものでない限り入りません。

linux.window.takeoutphotos.how.b5 = このバージョンは、JPEGとPNGの写真を読み取ります。動画はスキップし、HEICなどのほかの写真形式はスキップして数を数えます。

linux.window.takeoutphotos.how.b6 = TGZのアーカイブでは、確認したあと、選んだ写真のためにもう一度ローカルで読み取る必要があります。

linux.window.takeoutphotos.how.b7 = クラウド上のみのファイルはダウンロードしません。また、Googleにサインインしたり、エクスポートを自動で確認し続けたりすることは決してありません。

linux.window.takeoutphotos.how.trigger = スキャンのしくみ

linux.window.takeoutphotos.interrupted.changedheading = 一時停止中 · エクスポートが変更されました

linux.window.takeoutphotos.interrupted.changedscanbody = スキャン中にエクスポートが変更されたため、新しくスキャンを開始してください。ジャーナルには何も入りませんでした。

linux.window.takeoutphotos.interrupted.changedtransferbody = スキャン後にエクスポートが変更されたため、残りの写真を取り込むには、新しくスキャンを開始してください。

linux.window.takeoutphotos.interrupted.errorbodyinplace = このインポートは、完了する前に中断されました。変更していないエクスポートを再スキャンし、もう一度確認して、残りの写真を取り込んでください。

linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } 変更していないエクスポートを再スキャンし、もう一度確認して、残りの写真を取り込んでください。

linux.window.takeoutphotos.interrupted.errorbodyrechoose = このインポートは、完了する前に中断されました。変更していないエクスポートをもう一度選んで再スキャンし、残りの写真を取り込むことを確認してください。

linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } 変更していないエクスポートをもう一度選んで再スキャンし、残りの写真を取り込むことを確認してください。

linux.window.takeoutphotos.interrupted.missingbody = ドライブを再接続するか、変更していないエクスポートの場所を指定して再スキャンし、残りの取り込みを完了してください。

linux.window.takeoutphotos.interrupted.missingheading = 再開できませんでした · エクスポートが見つかりません

linux.window.takeoutphotos.interrupted.offlineautobody = この実行の期限が切れる前にジャーナルが再接続すると、自動で再開します。そうでない場合は、変更していないエクスポートを再スキャンして完了できます。

linux.window.takeoutphotos.interrupted.offlineautoheading = 一時停止中 · ジャーナルを待っています

linux.window.takeoutphotos.interrupted.offlinemanualheading = 一時停止中 · ジャーナルに接続できません

linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = ジャーナルに接続できませんでした。再接続したら、変更していないエクスポートを再スキャンし、もう一度確認して、残りの写真を取り込んでください。

linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = ジャーナルに接続できませんでした。再接続したら、変更していないエクスポートをもう一度選んで再スキャンし、残りの写真を取り込むことを確認してください。

linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
   *[other] 取り込む写真があと{ $display }枚残っています。変更していないエクスポートを再スキャンし、もう一度確認して、残りを取り込んでください。
}

linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
   *[other] 取り込む写真があと{ $display }枚残っています。変更していないエクスポートをもう一度選んで再スキャンし、残りを取り込むことを確認してください。
}

linux.window.takeoutphotos.interrupted.restartbodyunknown = 前回のインポートは完了しませんでした。変更していないエクスポートをもう一度選んで再スキャンし、残りの写真を取り込むことを確認してください。

linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
   *[other] 選んだ写真{ $totalDisplay }枚中{ $doneDisplay }枚でインポートを一時停止中
}

linux.window.takeoutphotos.interrupted.restartheadingplain = インポートは一時停止中

linux.window.takeoutphotos.interrupted.scanbody = ジャーナルには何も入りませんでした。エクスポートはそのまま残ります。

linux.window.takeoutphotos.interrupted.scanheading = スキャンが完了しませんでした

linux.window.takeoutphotos.issue.cloud.body = solstoneアプリは、ダウンロードが始まらないように、クラウド上のみのファイルを開きません。先にエクスポート全体をローカルにダウンロードしてから、もう一度選んでください。

linux.window.takeoutphotos.issue.cloud.heading = { $count ->
   *[other] ファイル{ $display }個がこのコンピューターにダウンロードされていません
}

linux.window.takeoutphotos.issue.gap.bodyplural = Google Takeoutでは、写真とその日付のファイルが別々のパートに入ることがあります。パートをまたいで写真と日付のファイルが対応するように、スキャンの前にパート{ $missing }を追加してください。

linux.window.takeoutphotos.issue.gap.bodysingular = Google Takeoutでは、写真とその日付のファイルが別々のパートに入ることがあります。パートをまたいで写真と日付のファイルが対応するように、スキャンの前にパート{ $missing }を追加してください。

linux.window.takeoutphotos.issue.gap.headingplural = パート{ $missing }がありません

linux.window.takeoutphotos.issue.gap.headingsingular = パート{ $missing }がありません

linux.window.takeoutphotos.issue.location.body = ショートカット、エイリアス、ネットワークフォルダではなく、ローカルドライブ上のファイルかフォルダを選んでください。何もコピーされていません。

linux.window.takeoutphotos.issue.location.heading = エクスポートの場所に対応していません

linux.window.takeoutphotos.issue.mixed.body = 1つのGoogle Takeoutのエクスポートから、重複のない番号付きのZIPまたはTGZのパートを選んでください。

linux.window.takeoutphotos.issue.mixed.heading = これらのパートは一緒にスキャンできません

linux.window.takeoutphotos.issue.notphotos.body = solstoneアプリは、選んだものの中にGoogle フォトのエクスポートを見つけられませんでした。ファイルには手を加えません。

linux.window.takeoutphotos.issue.notphotos.bodysuggested = これはGoogle フォトではなく、{ $kind }のようです。代わりに「ファイルを選択…」から選んでください。

linux.window.takeoutphotos.issue.notphotos.heading = ここにGoogle フォトは見つかりませんでした

linux.window.takeoutphotos.issue.pickerlimit.body = 一度に選べるアーカイブのパートは128個までなので、以前に選んだパートも含めて、この選択は解除されました。「さらにパートを追加…」を使って、すべてのパートを最大128個ずつ選び直してから、スキャンを1回だけ開始してください。この上限は、新しいエクスポートが必要だという意味ではありません。以前のインポートと、一時停止中のインポートには影響しません。

linux.window.takeoutphotos.issue.pickerlimit.heading = 一度に選んだアーカイブのパートが多すぎます

linux.window.takeoutphotos.issue.unreadable.body = solstoneアプリは、このローカルのエクスポートを開けませんでした。ファイルがローカルドライブ上にあって読み取れることを確認して、もう一度お試しください。何もコピーされていません。

linux.window.takeoutphotos.issue.unreadable.heading = 選んだものを読み取れませんでした

linux.window.takeoutphotos.picker.helper = 1つのエクスポートのZIPまたはTGZのパートをすべて選ぶか、展開済みのGoogle Takeoutのフォルダを選んでください。

linux.window.takeoutphotos.preparing.archives = { $count ->
   *[other] アーカイブのパート{ $display }個を選択済み（{ $size }）
}

linux.window.takeoutphotos.preparing.folder = 展開済みのエクスポートフォルダ: { $folder }

linux.window.takeoutphotos.preparing.tgznote = TGZのパートは先頭から順に読み取られるため、スキャンと、選んだ写真の取り込みで、それぞれ1回ずつアーカイブをローカルで読み取ります。

linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
   *[other] パート{ $parts }を選択しています。Google Takeoutはエクスポートのパートの数を示さないため、残りのパートがあれば、スキャンの前に追加してください。
}

linux.window.takeoutphotos.prescan.disclosure = エクスポートは今の場所にそのまま残り、これからも主なコピーです。solstoneアプリがアーカイブ全体をコピーすることは決してなく、思い出に残る写真だけが小さなコピーとして入ります。大きなエクスポートは、ローカルでの読み取りに時間がかかることがあります。

linux.window.takeoutphotos.recap.leftout = { $count ->
   *[other] 選んだ写真のうち{ $display }枚は以前ジャーナルで除外されていたため、今回も除外されました。
}

linux.window.takeoutphotos.recap.matched = { $count ->
   *[other] 選んだ写真のうち{ $display }枚がすでにジャーナルにある写真と一致し、関連付けられたままになっています。
}

linux.window.takeoutphotos.recap.none = 新しく届いた写真はまだありません。

linux.window.takeoutphotos.recap.received = { $count ->
   *[other] 写真{ $display }枚はすでにジャーナルに届いていて、そのまま残ります。
}

linux.window.takeoutphotos.recap.suppressed = { $count ->
   *[other] 選んだ写真のうち{ $display }枚は以前ジャーナルから外されていたため、今回も除外されました。
}

linux.window.takeoutphotos.review.body = スキャンが完了しました。何かが入る前に、選んだ写真、期間、詳細をジャーナルで確認してください。エクスポートはそのまま残ります。

linux.window.takeoutphotos.review.bodyresuming = 変更していないエクスポートの再スキャンが完了しました。残りの写真を取り込むには、ジャーナルで確定してください。エクスポートはそのまま残ります。

linux.window.takeoutphotos.review.heading = ジャーナルで確認できます

linux.window.takeoutphotos.review.headingresuming = ジャーナルで確定できます

linux.window.takeoutphotos.scan.localdetail = 写真の詳細を読み取り、日付をローカルで対応させています。写真はまだ取り込まれていません。

linux.window.takeoutphotos.scan.localheading = エクスポートを元の場所のままスキャンしています…

linux.window.takeoutphotos.scan.partcounter = パート{ $done }/{ $total }

linux.window.takeoutphotos.scan.photoschecked = { $count ->
   *[other] 写真{ $display }枚を確認済み
}

linux.window.takeoutphotos.scan.photosfound = { $count ->
   *[other] 写真{ $display }枚が見つかりました
}

linux.window.takeoutphotos.scan.selectingdetail = ジャーナルが、それらの詳細をもとに、どの写真を日々に加えるかを選んでいます。写真はまだ取り込まれていません。

linux.window.takeoutphotos.scan.selectingheading = ジャーナルを使って思い出に残る写真を選んでいます…

linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
   *[other] 読み取れない項目{ $display }件をスキップ
}

linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
   *[other] 対応していない形式の写真{ $display }枚をスキップ
}

linux.window.takeoutphotos.setupabove = Google Takeoutの写真をスキャンするには、上の「エクスポートの検索」でジャーナルを接続してください。

linux.window.takeoutphotos.tile.attention = Google Takeoutの写真 · インポートを開いて理由を確認

linux.window.takeoutphotos.tile.paused = Google Takeoutの写真

linux.window.takeoutphotos.tile.review = Google Takeoutの写真を確認

linux.window.takeoutphotos.tile.scanning = Google Takeoutの写真

linux.window.takeoutphotos.tile.scanningword = スキャン中

linux.window.takeoutphotos.tile.sending = { $count ->
   *[other] Google Takeoutの写真{ $totalDisplay }枚中{ $doneDisplay }枚
}

linux.window.takeoutphotos.transfer.arrived = { $count ->
   *[other] 写真{ $display }枚がジャーナルに届きました。
}

linux.window.takeoutphotos.transfer.availability = ジャーナルが残す写真は、ジャーナルが説明を付けると、撮影された日に表示されます。

linux.window.takeoutphotos.transfer.heading = 選んだ写真を取り込んでいます…

linux.window.takeoutphotos.transfer.linked = { $count ->
   *[other] 写真{ $display }枚がすでにジャーナルにある写真と一致し、別のコピーを追加せずに関連付けられました。
}

linux.window.takeoutphotos.transfer.progressarrived = { $count ->
   *[other] 写真{ $totalDisplay }枚中{ $doneDisplay }枚がジャーナルに届きました
}

linux.window.takeoutphotos.transfer.progressfinished = { $count ->
   *[other] 選んだ写真{ $totalDisplay }枚中{ $doneDisplay }枚が完了
}

linux.window.takeoutphotos.transfer.tgznote = 選んだ写真をTGZのアーカイブからローカルで読み取っています。

linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
   *[other] スキャン中に、読み取れない項目{ $display }件をスキップしました。
}

linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
   *[other] スキャン中に、対応していない形式の写真{ $display }枚をスキップしました。
}

linux.window.takeoutphotos.unsupported.body = 元の場所のままスキャンしたGoogle Takeoutから写真を選ぶには、ジャーナルのアップデートが必要です。エクスポートはそのまま残り、コピーされません。

linux.window.takeoutphotos.unsupported.heading = Google Takeoutの写真をインポートするには、ジャーナルをアップデートしてください

linux.window.technicaldetails = 技術的な詳細

linux.window.terminal = ターミナル


linux.window.terminalbreath = solstoneアプリが受け取るのは、このコンピューターで自分が使う{ $literal1 }セッション（{ $literal2 }経由のものを含みます）だけで、受け取ったものはすべてジャーナルに入ります。

linux.window.terminalrestarting = ターミナルの受け取りを続けられませんでした。「再試行」を選んでください。

linux.window.terminaltmuxmissing = このコンピューターに{ $literal1 }が見つかりませんでした。{ $literal1 }をインストールしてから、「再試行」を選んでください。

linux.window.terminalwaitinglegacy = solstone for { $literal1 }がまだインストールされています。移行するには、ターミナルで{ $literal2 } terminal onを実行してください。

linux.window.thecopyisalreadygonesothis = コピーはすでにないため、ここの表示から消えるだけです。

linux.window.thiscomputer = このコンピューター

linux.window.thisremovesthecopyonthisdevice = このデバイス上のコピーを削除します。ジャーナルは、すでに持っているコピーを取り込む可能性があります。

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = このデバイス上のコピーを削除するため、ジャーナルには届きません。

linux.window.trying = 試しています…

linux.window.trynow = 今すぐ試す

linux.window.updates = アップデート

linux.window.whatiswaiting = 待機中のもの

linux.window.wontstartatlogin = このコンピューターにログインしても、solstoneアプリは起動しません。実行されていない間は、ターミナルも含めて、何も受け取りません。

linux.window.yourjournal = ジャーナル

linux.window.yourjournal.vc43fd4d5 = 自分の · ジャーナル
linux.windows.blocked = アプリは、ウェブの内容をアプリのほかの部分から切り離しておくサンドボックスを起動できませんでした。solstoneアプリで「ジャーナル」を開き、「状態を確認」を選んで、選択肢を見てください。
linux.windows.cantopen = 現在、ジャーナルウィンドウ、glow、タイルを開けません。
linux.windows.fix = 直すには、ターミナルで次を実行してください:
linux.windows.glowandtiles = 現在、glowとタイルを開けません。
linux.windows.inlineall = 現在、ジャーナルウィンドウ、glow、タイルを開けません。

linux.windows.inlinejournal = 現在、ジャーナルを専用のウィンドウで開けません。

linux.windows.journalonly = 現在、ジャーナルを専用のウィンドウで開けません。
linux.windows.missing = このコンピューターにないもの: { $names }
linux.windows.notice = 現在、glowとタイルを開けません。詳細を見るには、solstoneアプリで「ジャーナル」を開くか、ターミナルで{ $command }を実行してください。
linux.windows.unknownpackage = 直すには、パッケージマネージャーで、足りないものを含むパッケージをインストールしてください。

linux.windows.offer = このコンピューターでウェブの内容をアプリのほかの部分から切り離しておくには、許可が必要です。アプリは引き続き使えます。ジャーナルはブラウザで開けます。

linux.windows.options = ウィンドウをセットアップ

linux.windows.permission = 管理者が承認すると、アプリはお使いのlinuxアカウントで、これらのウィンドウを安全に起動できるようになります。linuxが、dpkgの実行について承認を求めます。dpkgは、ウィンドウで必要になったときに署名済みのアプリのファイルを確認するシステムサービスをインストールします。

linux.windows.updates = アプリはホームフォルダに置かれたままです。通常のアップデートで、もう一度承認を求められることはありません。

linux.windows.remove = 管理者はsolstone-window-serviceをアンインストールできます。アンインストールすると、このコンピューターを使うすべての人について、このサービスを使っているウィンドウが閉じます。

linux.windows.approve = 承認を求める

linux.windows.waiting = これらのウィンドウに必要なものを確認しています…

linux.windows.pending = linuxでのセットアップの完了を待っています…

linux.windows.checking = ウィンドウを確認しています…

linux.windows.ready = ウィンドウはチェックに通りました。「ジャーナルを開く」を選ぶか、glowまたはタイルをもう一度お試しください。

linux.windows.cancelled = セットアップはキャンセルされました。あとでここからもう一度試せます。

linux.windows.noadmin = linuxで承認を得られませんでした。管理者に相談してから、ここでもう一度お試しください。

linux.windows.incomplete = お使いのlinuxアカウントでのセットアップが完了しませんでした。もう一度試すには、「状態を確認」を選んでください。

linux.windows.failed = アプリはセットアップを完了できませんでした。もう一度試すには、「状態を確認」を選んでください。ヘルプが必要な場合は、support.solstone.appにアクセスしてください。

linux.windows.servicefailed = これらのウィンドウを起動するサービスがチェックに通りませんでした。もう一度試すには、「状態を確認」を選んでください。ヘルプが必要な場合は、support.solstone.appにアクセスしてください。

linux.windows.newer = このコンピューターには、より新しいバージョンのウィンドウサービスがあります。solstoneアプリをアップデートしてから、「状態を確認」を選んでください。

linux.windows.damaged = アプリはセットアップ用のファイルを検証できませんでした。solstoneアプリをアップデートしてから、もう一度お試しください。ヘルプが必要な場合は、support.solstone.appにアクセスしてください。

linux.windows.unavailable = 現在、アプリはこのコンピューターでこれらのウィンドウをセットアップできません。ジャーナルは引き続きブラウザで使えます。ヘルプが必要な場合は、support.solstone.appにアクセスしてください。

linux.windows.missingtools = このコンピューターには、アプリのセットアップに必要なものが足りません。管理者に相談してください。詳細を見るには、support.solstone.appにアクセスしてください。

linux.technical.delete = 削除

linux.shell.lateafternoon = こんにちは

linux.folders.software.confirmaction = 取り込む

linux.folders.software.confirmbody = ソフトウェアパッケージの中にあるもののうち、選んだ種類と期間に合うものがジャーナルに入ります。数千個のファイルになることもあり、あとでこれをオフにしても、ジャーナルに残ります。

linux.folders.software.confirmtitle = ソフトウェアパッケージを取り込みますか？

linux.folders.software.heading = ソフトウェアパッケージ

linux.folders.software.leftout = 除外中のソフトウェアパッケージ

linux.folders.software.offnote = ツールキット、コードライブラリ、ビルドの生成物は、通常は自分で作ったものではないため、これをオンにしない限り除外されます。

linux.folders.software.onnote = ツールキット、コードライブラリ、ビルドの生成物も入りますが、選んだ種類と期間に合うものだけです。

linux.folders.software.showall = { $count }個をすべて表示

linux.folders.software.staysnote = すでにジャーナルにあるものは残ります。

linux.folders.software.toggle = ソフトウェアパッケージを取り込む

linux.home.screenlockunseen = 画面がロックされているかどうかをアプリが判別できないため、画面をロックしても、画面、デスクトップのアクティビティ、ブラウザの受け取りは停止しません。
