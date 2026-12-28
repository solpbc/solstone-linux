linux.cli.agreewithoutbeingasked = 묻지 않고 동의

linux.cli.anothercopyofthesolstoneappisalreadyrunning = 이 로그인 계정에서 solstone 앱이 이미 하나 더 실행 중이므로 이 앱은 시작하지 않았습니다. 이미 실행 중인 solstone 앱을 중지한 다음 다시 시도하세요.

linux.cli.browserendpointisnottrusted = 브라우저 엔드포인트를 신뢰할 수 없습니다

linux.cli.cachedays = { $count ->
   *[other] { $count }일간
}

linux.cli.cachesegments = { $count ->
   *[other] 구간 { $count }개
}

linux.cli.cachesummary = { $ws1 }{ $segments }, { $days }, { $size } MB

linux.cli.cachex = 캐시:{ $ws1 } { $value1 }

linux.cli.cachexnotcreatedyet = 캐시:{ $ws1 } { $value1 } (아직 만들지 않음)

linux.cli.commandoutputexceededitsbound = 명령 출력이 제한을 초과했습니다

linux.cli.commandtimedout = 명령 시간이 초과되었습니다

linux.cli.configupdateerrorx = 구성 업데이트 오류: { $error }

linux.cli.configx = 구성:   { $value1 }

linux.cli.confirmyourjournalsmarkexitcodes0pairedand = 내 저널의 표식을 확인합니다.{ $ws1 }종료 코드:{ $ws2 }0{ $ws3 }페어링되고 확인됨, 또는 이미 확인됨{ $ws4 }1{ $ws5 }페어링되지 않음, 변경된 것 없음, 또는 터미널 없음{ $ws6 }2{ $ws7 }사용법 오류{ $ws8 }5{ $ws9 }보류됨

linux.cli.couldnotdiscardthebrowserpagesx = 브라우저 페이지를 버리지 못했습니다: { $error }

linux.cli.couldnotstartx = 시작하지 못했습니다: { $error }

linux.cli.couldntkeepthatlinkforthe = 창에서 사용할 그 링크를 보관하지 못했습니다: { $error }

linux.cli.credentialabsent = 자격 증명 없음

linux.cli.discardfailed = 버리기 실패

linux.cli.discardreplytoolarge = 버리기 응답이 너무 큽니다

linux.cli.discardwaitingbrowserpages = 대기 중인 브라우저 페이지 버리기

linux.cli.drawcursor = 커서 표시

linux.cli.editsettings = 설정 편집

linux.cli.enterapositiveinteger = 양의 정수를 입력하세요.

linux.cli.enteryorn = { $literal1 } 또는 { $literal2 } 중 하나를 입력하세요.

linux.cli.erroreditingsettingsx = 설정을 편집하지 못했습니다: { $error }

linux.cli.errorx = 오류: { $error }

linux.cli.howmanyminutestopausefordefaultuntilyouresu = 일시 중지할 시간(분) (기본값: 재개할 때까지)

linux.cli.incompletesegments = { $count ->
   *[other] { $ws1 }미완료 구간 { $count }개
}

linux.cli.installgnomeandkwinactivityhelperassets = { $command1 } 및 { $command2 } 활동 보조 프로그램 파일 설치

linux.cli.installsystemduserservice = systemd 사용자 서비스 설치

linux.cli.invaliddiscardreply = 버리기 응답이 올바르지 않습니다

linux.cli.journalversionx = 저널 버전: { $version-str }

linux.cli.linkedprivatestateisalreadyinuse = 연결된 내부 상태를 이미 사용 중입니다

linux.cli.missingexecutabledirectory = 실행 파일의 디렉터리가 없습니다

linux.cli.moveexistingsolstonetmuxinto = 기존 solstone for { $command0 } 설치를 이 앱으로 옮기기

linux.cli.nosessionbussothereisnodesktoptosetupx = 세션 버스가 없어 설정할 데스크톱이 없습니다: { $error }

linux.cli.notset = (설정되지 않음)

linux.cli.pairthisdevicewithyourjournal = 이 기기를 내 저널과 페어링

linux.cli.pairthisdevicewithyourjournalexitcodes0pair = 이 기기를 내 저널과 페어링합니다.{ $ws1 }종료 코드:{ $ws2 }0{ $ws3 }페어링되고 확인됨, 또는 이미 확인됨{ $ws4 }1{ $ws5 }페어링되지 않음, 변경된 것 없음, 또는 터미널 없음{ $ws6 }2{ $ws7 }사용법 오류{ $ws8 }5{ $ws9 }보류됨

linux.cli.pauseintake = 수신 일시 중지

linux.cli.resumeintake = 수신 재개

linux.cli.screenaudiodesktopactivityoff = 화면, 오디오, 데스크톱 활동: on 또는 off

linux.cli.segmentdurationinsecondsdefault300 = 구간 길이(초) (기본값: 300)

linux.cli.segmentintervalseconds = 구간 간격(초)

linux.cli.servicex = { $ws1 }서비스: { $value1 }

linux.cli.settingsboolprompt = { $label } [{ $answer }]:{ $ws1 }

linux.cli.settingsintprompt = { $label } [{ $current }]:{ $ws1 }

linux.cli.settingssavedtox = { $ws1 }설정을 저장한 위치: { $value1 }

linux.cli.setupappalreadyrunning = solstone 앱이 실행 중이어서 초기 설정을 시작하지 못했습니다. 먼저 solstone 앱을 중지한 다음 다시 시도하세요. 사용된 입력은 없으며, 앱 상태, 구성, 내부 상태는 변경되지 않았습니다.

linux.cli.setupconfigfailed = solstone 앱이 구성을 안전하게 업데이트하지 못해 페어링하기 전에 초기 설정에 실패했습니다.

linux.cli.setupconnectionfailed = 초기 설정에 실패했습니다: solstone 앱이 내 저널에 연결하지 못했습니다.

linux.cli.setupfailedx = 초기 설정에 실패했습니다: { $error }

linux.cli.setupthegnomepaneliconwherepauseandresumel = 일시 중지와 재개가 있는 { $command1 } 패널 아이콘 설정

linux.cli.showstatus = 상태 표시

linux.cli.showwhetherterminaliswhat = 터미널이 켜져 있는지, 무엇을 하고 있는지 표시

linux.cli.showyourappandjournalversions = 앱과 저널 버전 표시

linux.cli.startatlogin = 로그인할 때 solstone 앱 시작: on 또는 off

linux.cli.startatloginnotinstalled = solstone 앱이 이 컴퓨터에서 실행되도록 아직 설정되지 않았습니다. { $literal1 } 명령을 실행하면 지금 시작되고, 로그인할 때도 시작됩니다.

linux.cli.startpaused = 일시 중지된 상태로 시작

linux.cli.startupcouldnotcontinuebecausethesolstoneapp = solstone 앱이 이전 실행의 동기화 상태를 지우지 못해 시작을 계속하지 못했습니다. solstone 앱이 로컬 데이터를 쓸 수 있는지 확인한 다음 다시 시도하세요.

linux.cli.startupcouldnotcontinuebecausethesolstoneapp2 = solstone 앱이 로컬 데이터를 안전하게 준비하지 못해 시작을 계속하지 못했습니다. solstone 앱이 로컬 데이터를 쓸 수 있는지 확인한 다음 다시 시도하세요.

linux.cli.streamnamedefaultstohostnamederived = 스트림 이름(기본값: 호스트 이름에서 따옴)

linux.cli.streamx = 스트림: { $stream }

linux.cli.terminaloffstatus = 터미널: { $command3 } 또는 status

linux.cli.thesetakeeffectthenexttimethesolstoneappsta = 이 설정은 다음에 solstone 앱이 시작할 때 적용됩니다.

linux.cli.thesolstoneappforlinuxtakesinwhatyousharew = linux용 solstone 앱은 앱에 공유한 것을 받고, 그 모두가 내 저널에 들어갑니다. solstone의 일부입니다.

linux.cli.turnterminal = 터미널 켜기

linux.cli.turnterminaloff = 터미널 끄기

linux.cli.uninstallsystemduserservice = systemd 사용자 서비스 제거

linux.cli.verifyinstallprerequisites = 설치에 필요한 조건 확인

linux.cli.windowscopeexitedx = 창 범위가 종료되었습니다: { $status }

linux.health.idleconfirmingwithyourjournal = 활동 없음, 내 저널에 확인하는 중

linux.health.idleconnected = 활동 없음, 연결됨

linux.health.idleconnecting = 활동 없음, 연결 중

linux.health.idleconnectionunavailableheldonthisdevice = 활동 없음, 연결을 사용할 수 없음(이 기기에 보관 중)

linux.health.idleconnectionunavailableheldonthisdevice2 = 활동 없음, 연결을 사용할 수 없음, 이 기기에 보관 중

linux.health.idlenostatus = 활동 없음, 상태 정보 없음

linux.health.idleofflineheldonthisdevice = 활동 없음, 오프라인(이 기기에 보관 중)

linux.health.idleofflineheldonthisdevice2 = 활동 없음, 오프라인, 이 기기에 보관 중

linux.health.idlepairagain = 활동 없음, 다시 페어링 필요

linux.health.idlepairingnotsaved = 활동 없음, 페어링이 저장되지 않음

linux.health.idlepairingrequired = 활동 없음, 페어링 필요

linux.health.idlepairingunsafe = 활동 없음, 페어링이 안전하지 않음

linux.health.idlesyncing = 활동 없음, 동기화 중

linux.health.idlesyncuptodate = 활동 없음, 동기화 최신 상태

linux.health.idleupdaterequired = 활동 없음, 업데이트 필요

linux.health.journalmark = 내 저널:{ $ws1 }   { $paired }

linux.health.markclaim = { $spoken }{ $ws1 }({ $claim })

linux.health.markclaimed = 주장됨, 검증되지 않음

linux.health.n0pending = 대기 중 0개

linux.health.noidentitypresented = 제시된 신원 없음

linux.health.onconfirmingwithyourjournal = 켜짐, 내 저널에 확인하는 중

linux.health.onconnected = 켜짐, 연결됨

linux.health.onconnecting = 켜짐, 연결 중

linux.health.onconnectionunavailableheldonthisdevice = 켜짐, 연결을 사용할 수 없음(이 기기에 보관 중)

linux.health.onconnectionunavailableheldonthisdevice2 = 켜짐, 연결을 사용할 수 없음, 이 기기에 보관 중

linux.health.onnostatus = 켜짐, 상태 정보 없음

linux.health.onofflineheldonthisdevice = 켜짐, 오프라인(이 기기에 보관 중)

linux.health.onofflineheldonthisdevice2 = 켜짐, 오프라인, 이 기기에 보관 중

linux.health.onpairagain = 켜짐, 다시 페어링 필요

linux.health.onpairingnotsaved = 켜짐, 페어링이 저장되지 않음

linux.health.onpairingrequired = 켜짐, 페어링 필요

linux.health.onpairingunsafe = 켜짐, 페어링이 안전하지 않음

linux.health.onsyncing = 켜짐, 동기화 중

linux.health.onsyncuptodate = 켜짐, 동기화 최신 상태

linux.health.onupdaterequired = 켜짐, 업데이트 필요

linux.health.pendingunconfirmed = 대기 개수 확인되지 않음

linux.health.sighting = { $header }:{ $ws1 }응답한 대상:{ $ws2 }{ $answer }{ $ws3 }{ $paired }{ $footer }

linux.health.syncconfirmingwithyourjournal = 동기화: 내 저널에 확인하는 중

linux.health.syncconnecteduptodate = 동기화: 연결됨; 최신 상태

linux.health.syncconnecting = 동기화: 연결 중

linux.health.syncconnectingwaitwhilethisdeviceconnectstoy = 동기화: 연결 중; 이 기기가 내 저널에 연결되는 동안 기다리세요

linux.health.syncconnectionunavailableheldonthisdevice = 동기화: 연결을 사용할 수 없음; 이 기기에 보관 중

linux.health.syncconnectionunavailableheldonthisdevicerest = 동기화: 연결을 사용할 수 없음; 이 기기에 보관 중; solstone 앱을 다시 시작하세요; 계속되면 이 기기를 다시 페어링하세요

linux.health.syncconnectionunavailablerestartthesolstoneapp = 동기화: 연결을 사용할 수 없음; solstone 앱을 다시 시작하세요; 계속되면 이 기기를 다시 페어링하세요

linux.health.synchealthconnectingwaitwhilethisdeviceconnec = 동기화 상태: 연결 중; 이 기기가 내 저널에 연결되는 동안 기다리세요

linux.health.synchealthconnectionunavailablerestartthesolst = 동기화 상태: 연결을 사용할 수 없음; solstone 앱을 다시 시작하세요; 계속되면 이 기기를 다시 페어링하세요

linux.health.synchealthofflineheldonthisdevicewillretry = 동기화 상태: 오프라인; 이 기기에 보관 중; 다시 시도할 예정

linux.health.synchealthpairingnotsavedfixthisdevicespair = 동기화 상태: 페어링이 저장되지 않음; 이 기기의 페어링 권한을 바로잡은 다음 solstone 앱을 다시 시작하세요

linux.health.synchealthpairingunsaferepairthisdevicespair = 동기화 상태: 페어링이 안전하지 않음; 이 기기의 페어링을 복구하고 solstone 앱을 다시 시작하세요

linux.health.synchealthpairthisdevicewithyourjournal = 동기화 상태: 이 기기를 내 저널과 페어링하세요

linux.health.synchealthpairthisdevicewithyourjournalagain = 동기화 상태: 이 기기를 내 저널과 다시 페어링하세요

linux.health.synchealthupdaterequiredupdatethesolstoneapp = 동기화 상태: 업데이트 필요; solstone 앱을 업데이트하세요

linux.health.synchealthwaiting = 동기화 상태: 연결됨; 동기화 대기 중

linux.health.synchealthwaitwhilethisdeviceconfirmswithyou = 동기화 상태: 이 기기가 내 저널에 확인하는 동안 기다리세요

linux.health.synchealthyourjournalisreceivingnotconfirmed = 동기화 상태: 동기화 중; 내 저널이 아직 확인하지 않음

linux.health.syncingfallback = 동기화 중...

linux.health.syncnostatus = 동기화: 상태 정보 없음

linux.health.syncnostatusfromthesolstoneapprightnow = 동기화: 지금은 solstone 앱에서 온 상태 정보가 없음

linux.health.syncnostatusthesolstoneappisnotrunningorha = 동기화: 상태 정보 없음; solstone 앱이 실행 중이 아니거나 아직 상태 정보가 없음

linux.health.syncofflineheldonthisdevicewillretry = 동기화: 오프라인; 이 기기에 보관 중; 다시 시도할 예정

linux.health.syncofflinewillretry = 동기화: 오프라인; 다시 시도할 예정

linux.health.syncpairagain = 동기화: 다시 페어링 필요

linux.health.syncpairagainpairthisdevicewithyourjournala = 동기화: 다시 페어링 필요; 이 기기를 내 저널과 다시 페어링하세요

linux.health.syncpairingnotsaved = 동기화: 페어링이 저장되지 않음

linux.health.syncpairingnotsavedfixthisdevicespairingper = 동기화: 페어링이 저장되지 않음; 이 기기의 페어링 권한을 바로잡은 다음 solstone 앱을 다시 시작하세요

linux.health.syncpairingrequired = 동기화: 페어링 필요

linux.health.syncpairingrequiredpairthisdevicewithyourjou = 동기화: 페어링 필요; 이 기기를 내 저널과 페어링하세요

linux.health.syncpairingunsafe = 동기화: 페어링이 안전하지 않음

linux.health.syncpairingunsaferepairthisdevicespairingand = 동기화: 페어링이 안전하지 않음; 이 기기의 페어링을 복구하고 solstone 앱을 다시 시작하세요

linux.health.syncpairthisdevicewithyourjournal = 동기화: 이 기기를 내 저널과 페어링하세요

linux.health.syncpairthisdevicewithyourjournalagain = 동기화: 이 기기를 내 저널과 다시 페어링하세요

linux.health.syncprogress = 동기화: { $progress }

linux.health.syncsyncingyourjournalisreceivingnotconfirmed = 동기화: 동기화 중; 내 저널이 아직 확인하지 않음

linux.health.syncupdaterequiredupdatethesolstoneapp = 동기화: 업데이트 필요; solstone 앱을 업데이트하세요

linux.health.syncupdatethesolstoneapp = 동기화: solstone 앱을 업데이트하세요

linux.health.syncuptodate = 동기화: 최신 상태

linux.health.syncwaiting = 동기화: 연결됨; 동기화 대기 중

linux.health.syncwaitwhilethisdeviceconfirmswithyourjourn = 동기화: 이 기기가 내 저널에 확인하는 동안 기다리세요

linux.health.syncwaitwhilethisdeviceconnectstoyourjournal = 동기화: 이 기기가 내 저널에 연결되는 동안 기다리세요

linux.health.thesolstoneappisnotrunningorhasnostatusyet = solstone 앱이 실행 중이 아니거나 아직 상태 정보가 없음

linux.health.unknownjournalseenatx = { $address }에서 알 수 없는 저널이 확인됨

linux.health.unknownjournalseenthroughtherelay = 릴레이를 통해 알 수 없는 저널이 확인됨

linux.health.uptodateat = 동기화 상태: { $timestamp } 기준 최신 상태

linux.health.waitingforyoutoconfirmyourjournalsmarknothi = 내 저널의 표식을 확인할 때까지 기다리는 중입니다. 확인하기 전까지는 대기 중인 것이 하나도 내 저널에 들어가지 않습니다.{ $ws1 }준비되면 실행하세요: { $literal2 }

linux.tray.aboutsolstone = solstone 정보

linux.tray.cachexmb = 캐시: { $value1 } MB

linux.tray.cantcheckwhichsessionisinfront = 어느 세션이 맨 앞에 있는지 확인할 수 없음

linux.tray.cantreachyourdesktop = 데스크톱에 연결할 수 없음

linux.tray.connectedallcaughtup = 연결됨 · 밀린 항목 없음

linux.tray.connectedwaitingcount = { $count ->
   *[other] 연결됨 · { $count }개 대기 중
}

linux.tray.connectedwaitingunconfirmed = 연결됨 · 동기화 대기 중

linux.tray.connecting = 연결 중…

linux.cli.automatic = 단독으로 설치한 앱의 자동 업데이트 확인 또는 변경

linux.cli.autoon = 자동 업데이트가 켜져 있습니다. 앱이 하루에 한 번 확인합니다. 끄려면 터미널에서 solstone-linux update --automatic off 명령을 실행하세요.

linux.cli.autooff = 자동 업데이트가 꺼져 있습니다. 켜려면 터미널에서 solstone-linux update --automatic on 명령을 실행하세요.

linux.cli.autopaused = 두 번 실패하여 자동 업데이트가 일시 중지되었습니다. 일일 확인을 재개하려면 터미널에서 solstone-linux update --automatic on 명령을 실행하세요.

linux.cli.autoinactive = 자동 업데이트가 켜져 있지만 일일 확인이 예약되어 있지 않습니다. 다시 설정하려면 터미널에서 solstone-linux update --automatic on 명령을 실행하세요.

linux.cli.autounavailable = 이 명령은 solstone 설치 프로그램으로 홈 폴더에 앱만 설치한 경우에 작동합니다. 내 저널도 함께 설치했으면 solstone update --automatic status 명령을 실행하세요.

linux.cli.autofailed = 앱이 자동 업데이트 설정을 확인하지 못했습니다. 데스크톱에 로그인한 다음 solstone-linux update --automatic status 명령을 실행하세요. 도움을 받으려면 support.solstone.app 사이트를 방문하세요.

linux.tray.idlescreeninactive = 활동 없음(화면 비활성)

linux.tray.n15minutes = 15분

linux.tray.n1hour = 1시간

linux.tray.n30minutes = 30분

linux.tray.notpaired = 페어링되지 않음

linux.tray.notrunning = 실행 중이 아님

linux.tray.offlinewaitingcount = { $count ->
   *[other] 오프라인 · { $count }개 대기 중
}

linux.tray.openjournal = 저널 열기

linux.tray.opensettings = 설정 열기

linux.tray.pausedxmremaining = { $count ->
   *[other] 일시 중지됨({ $count }분 남음)
}

linux.tray.quitsolstone = solstone 끝내기

linux.tray.resume = 재개

linux.tray.resumexmremaining = { $count ->
   *[other] 재개({ $count }분 남음)
}

linux.tray.screenintakecantstart = 화면 수신을 시작할 수 없음

linux.tray.screenintakecouldntstart = 화면 수신을 시작하지 못함

linux.tray.screenneedsattention = 화면 확인 필요

linux.tray.screensharingnotallowed = 화면 공유가 허용되지 않음

linux.tray.tooltip = { $status }{ $break }{ $health }

linux.tray.untiliresume = 재개할 때까지

linux.tray.waitingforscreenintake = 화면 수신 대기 중

linux.tray.waitingforyourdesktop = 데스크톱을 기다리는 중

linux.tray.waitingnoneofyoursessionsisinfront = 대기 중(내 세션 중 맨 앞에 있는 것이 없음)

linux.tray.waitingyoursessionisntinfront = 대기 중(내 세션이 맨 앞에 있지 않음)
