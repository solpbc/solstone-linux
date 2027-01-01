linux.about.ageday = { $count ->
   *[other] { $formatted }일 전
}

linux.about.agehour = { $count ->
   *[other] { $formatted }시간 전
}

linux.about.ageminute = { $count ->
   *[other] { $formatted }분 전
}

linux.about.app = linux 데스크톱 앱

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = 저널

linux.about.lastseen = { $journal } · 마지막으로 확인됨: { $age }

linux.about.now = 방금

linux.about.unknown = 저널 버전을 알 수 없음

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

linux.addmore.browseall = 내 저널의 모든 가져오기 도구 둘러보기

linux.addmore.browsealldesc = 일기 앱, 블로그, AI 채팅, 메모, 신체

linux.addmore.checkingstatusnote = 상태 확인 중…

linux.addmore.choosefiles = 이 컴퓨터에서 파일 선택

linux.addmore.choosefilesdesc = PDF, 오디오, 이미지 또는 앱 내보내기 파일

linux.addmore.devicesunavailable = 지금은 다른 기기 중 어떤 기기가 이 소스를 사용하는지 불러오지 못했습니다.

linux.addmore.empty = "{ $query }"에 대한 검색 결과가 없습니다.

linux.addmore.guide = 가이드

linux.addmore.includesfamily = { $member } 포함

linux.addmore.loadingnote = 내 저널을 확인하는 중…

linux.addmore.localbrowsersdesc = 브라우저에서 허용한 사이트의 페이지

linux.addmore.localclaudecodedesc = Claude Code에 입력한 내용, 그 직전의 답변, 각 세션의 마지막 답변

linux.addmore.localcodexdesc = Codex에 입력한 내용, 그 직전의 답변, 각 세션의 마지막 답변

linux.addmore.localfoldersdesc = 선택한 폴더의 메모, 문서, 사진

linux.addmore.localobsidiandesc = 로컬 보관함의 Markdown 메모

linux.addmore.localscreendesc = 내 화면과 데스크톱 활동

linux.addmore.localscreenshotsdesc = 이 컴퓨터에 저장된 스크린샷

linux.addmore.localterminaldesc = 이 컴퓨터의 tmux 세션

linux.addmore.needsjournal = 저널 필요

linux.addmore.offlinenote = 지금은 내 저널에 연결하지 못했습니다. 이 컴퓨터의 소스와 파일 가져오기는 계속 작동합니다.

linux.addmore.openfailed = 지금은 내 저널을 열지 못했습니다. 다시 시도하세요.

linux.addmore.openimports = 내 저널에서 가져오기 열기

linux.addmore.opensources = 내 저널에서 소스 열기

linux.addmore.refusednote = 내 저널이 더 이상 이 컴퓨터의 연결을 허용하지 않습니다. 다시 페어링하면 저널에 연결되는 소스, 앱 가져오기 도구, 다른 기기용 소스를 볼 수 있습니다.

linux.addmore.searcharia = 소스, 앱, 가져오기 검색

linux.addmore.searchplaceholder = 소스, 앱, 내보내기 파일 검색

linux.addmore.sectionimports = 파일 가져오기 또는 다른 앱에서 가져오기

linux.addmore.sectionlocal = 이 컴퓨터에서

linux.addmore.sectionlocalactive = 이미 사용 중

linux.addmore.sectionotherdevices = 다른 기기에서 사용 가능

linux.addmore.sectionsyncs = 내 저널에 연결

linux.addmore.servicedownnote = solstone 앱이 실행 중이 아니거나 지금 응답하지 않습니다.

linux.addmore.setup = 설정

linux.addmore.unpairednote = 저널을 연결하면 저널에 연결되는 소스, 앱 가져오기 도구, 다른 기기용 소스를 볼 수 있습니다.

linux.addmore.unsupportednote = 여기에서 저널 소스와 가져오기 도구를 둘러보려면 내 저널을 업데이트하세요.

linux.addmore.usedon = 사용 중인 기기: { $devices }

linux.agents.automationwarning = 직접 입력하는 세션에만 사용하세요. 여기에서 다른 도구가 { $agent }의 실행을 제어하거나 래핑한다면 사용하지 마세요. 자동으로 입력된 내용도 직접 입력한 내용과 똑같아 보이기 때문입니다.

linux.agents.checking = 세션 확인 중…

linux.agents.checkingdetail = { $agent } 세션을 확인하는 중…

linux.agents.choicehelper = "계속 켜 두기"를 선택하면 기존 기록이 내 저널에 들어가고, 새 세션을 위해 소스가 계속 켜져 있습니다. "한 번만 가져오기"를 선택하면 기존 기록을 한 번 가져오고 소스는 꺼진 상태로 유지됩니다.

linux.agents.claudecodebreath = solstone 앱은 Claude Code에 입력한 내용을 그 직전의 답변과 함께 받고, 세션에 30분 동안 활동이 없으면 그 세션의 마지막 답변도 받습니다. 이 모든 것은 내 저널에 들어갑니다. 도구 출력과 비대화형 세션 또는 SDK 세션은 제외됩니다. Claude Code가 보관하는 대화 기록보다 오래된 프롬프트는 답변 없이 들어옵니다.

linux.agents.cli.about = Claude Code 및 Codex 세션 소스 관리

linux.agents.cli.busyline = { $agent } 세션 처리 중…

linux.agents.cli.helpwarning = 직접 입력하는 세션에만 사용하세요. 여기에서 다른 도구가 Claude Code나 Codex의 실행을 제어하거나 래핑한다면 사용하지 마세요. 자동으로 입력된 내용도 직접 입력한 내용과 똑같아 보이기 때문입니다.

linux.agents.cli.nonefound = 기본 위치에서 Claude Code나 Codex 세션 로그를 찾지 못했습니다.

linux.agents.cli.notdetected = 기본 위치에서 { $agent } 세션 로그를 찾지 못했습니다.

linux.agents.cli.offabout = 코딩 에이전트 소스 끄기

linux.agents.cli.onabout = 코딩 에이전트 소스 켜기(기존 기록 포함)

linux.agents.cli.onceabout = 소스를 켜지 않고 기존 기록을 한 번만 가져오기

linux.agents.cli.oncestarted = { $agent } 기록을 한 번 가져오고 있습니다. 끝나면 { $agent } 소스는 꺼진 상태로 유지됩니다.

linux.agents.cli.statusabout = 감지된 코딩 에이전트 소스와 그 상태 표시

linux.agents.cli.statusline = { $agent }: { $state }

linux.agents.cli.turnedoff = { $agent } 소스가 꺼져 있습니다. 이미 내 저널에 있는 것은 그대로 남습니다.

linux.agents.cli.turnedon = { $agent } 소스가 켜져 있으며, 기존 기록도 포함됩니다.

linux.agents.cli.warning = 참고: 직접 입력하는 세션에만 사용하세요. 여기에서 다른 도구가 { $agent }의 실행을 제어하거나 래핑한다면 사용하지 마세요. 자동으로 입력된 내용도 직접 입력한 내용과 똑같아 보이기 때문입니다.

linux.agents.codexbreath = solstone 앱은 Codex에 입력한 내용을 그 직전의 답변과 함께 받고, 세션에 30분 동안 활동이 없으면 그 세션의 마지막 답변도 받습니다. 이 모든 것은 내 저널에 들어갑니다. 도구 출력과 비대화형 세션 또는 SDK 세션은 제외됩니다.

linux.agents.importing = 기록 가져오는 중…

linux.agents.importingdetail = { $agent } 기록을 가져오는 중…

linux.agents.importonce = 한 번만 가져오기

linux.agents.keepon = 계속 켜 두기

linux.agents.paused = solstone 앱이 일시 중지된 동안 이 소스도 일시 중지됩니다.

linux.agents.staysinjournal = 이 소스를 꺼도 이미 내 저널에 있는 것은 그대로 남습니다.

linux.agents.trouble = { $agent } 세션에 문제가 있습니다. { $agent } 세션 로그를 읽을 수 있는지, 내 저널에 연결할 수 있고 내 저널이 최신 상태인지 확인한 다음 다시 시도하세요.

linux.agents.troublesub = 완료하지 못함

linux.agents.turnoff = 끄기

linux.agents.waiting = { $count ->
   *[other] { $display }개 동기화 대기 중
}

linux.bin.solstoneterminal.couldnotinstallsiginthandler = { $literal1 } 처리기를 설치하지 못했습니다: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = { $literal1 } 처리기를 설치하지 못했습니다: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: 실행 파일은 절대 경로여야 합니다

linux.bin.solstoneterminal.nothinghere = { $value1 }: 여기에 아무것도 없습니다

linux.bin.solstoneterminal.stillrunning = { $value1 }: 아직 실행 중입니다

linux.browser.status.browserconnected = 브라우저: { $value1 } 연결됨

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }이 컴퓨터의 브라우저 페이지 { $value1 }, 내 저널에 들어가려고 대기 중

linux.browser.status.chromeedge = Chrome 또는 Edge

linux.browser.status.ifyouhaventyet = { $ws1 }아직 추가하지 않았다면 { $served } 브라우저에 solstone 확장 프로그램을 추가하세요: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.clipboard.agentinstructions = linux용 solstone 앱(저장소: { $repo })
    소스 코드: { $repository }
    설정 방법과 아키텍처는 { $install } 주소의 INSTALL.md를 읽으세요.
    구성: { $config_path }
    구간: { $captures_dir }
    로그: { $logs }
    서비스: { $service }

linux.control.screenandaudioneedyourdesktopsession = 화면 및 오디오: 데스크톱 세션이 필요하지만 실행 중인 세션이 없습니다

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }solstone for { $literal2 } 앱이 중지되어 있었으므로 터미널은 꺼진 상태로 유지됩니다

linux.control.terminalhistorycontinued = { $ws1 }터미널 기록: 이어짐

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }터미널 기록: 이전 페어링으로 이어짐

linux.control.thesolstoneappdidnotanswerin = solstone 앱이 제시간에 응답하지 않았습니다. 잠시 후 다시 시도하세요.

linux.control.thesolstoneappisntrunning = { $ws1 }solstone 앱이 실행 중이 아닙니다

linux.control.thesolstoneappisntrunningstart = solstone 앱이 실행 중이 아닙니다. 앱을 시작한 다음 다시 시도하세요.

linux.control.thesolstoneappisstartingtryagain = solstone 앱이 시작되는 중입니다. 잠시 후 다시 시도하세요

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }확인 필요: 지원팀에 문의하세요

linux.copy.aboutheading = solstone 정보

linux.copy.aboutmadeby = { $literal1 }가 만들었습니다.

linux.copy.activityonly = 활동만

linux.copy.activityroute = 활동 경로

linux.copy.anythingwaitingsyncstaysthis = 동기화 대기 중인 항목은 이 컴퓨터에 남아 있습니다. 해야 할 일을 확인하려면 다음 명령을 실행하세요: { $literal1 }

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = 동기화 대기 중인 항목은 이 컴퓨터에 남아 있습니다. 내 저널에 연결할 수 있게 되면 solstone 앱이 다시 시도합니다.

linux.copy.appsleftoutofdesktopactivity = 데스크톱 활동에서 제외한 앱

linux.copy.appversion = 앱 버전

linux.copy.attentioncount = { $count ->
   *[other] { $formatted }개 확인 필요
}

linux.copy.audio = 오디오

linux.copy.audiointakecancontinue = 오디오 수신은 계속할 수 있습니다.

linux.copy.availablelogsareshownbelowcheckthenotesforg = 사용할 수 있는 로그가 아래에 표시됩니다. 사본을 저장하기 전에 빠진 부분이 있는지 안내를 확인하세요.

linux.copy.cancelpairing = 페어링 취소

linux.copy.checkingstatus = 상태 확인 중…

linux.copy.checkstatus = 상태 확인

linux.copy.choose = 선택

linux.copy.choosefolder = 폴더 선택

linux.copy.choosefolder.v4cba918b = 폴더 선택…

linux.copy.chooseobsidianvault = { $literal1 } 보관함 선택

linux.copy.configfile = 구성 파일

linux.copy.confirming = 확인 중…

linux.copy.confirmyourjournalsmark = 내 저널의 표식 확인

linux.copy.connected = 연결된 저널

linux.copy.connecting = 연결 중…

linux.copy.connectjournal = 내 저널에 연결

linux.copy.copysaved = 사본을 저장했습니다.

linux.copy.couldntcheckwhetherallyoursettingsweresaved = 모든 설정이 저장되었는지 확인하지 못했습니다. 다시 시도하기 전에 설정을 다시 읽으세요.

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = 수신이 일시 중지되었는지 확인하지 못했습니다. 다시 시도하기 전에 상태를 확인하세요.

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = 수신이 재개되었는지 확인하지 못했습니다. 다시 시도하기 전에 상태를 확인하세요.

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = 페어링이 끝났는지 확인하지 못했습니다. 다시 시도하기 전에 상태를 확인하세요.

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = 그 링크를 열지 못했습니다. { $literal1 } 사이트를 방문하거나 { $literal2 } 주소로 이메일을 보내세요.

linux.copy.couldntopenthesolstonewindow = solstone 창을 열지 못했습니다

linux.copy.couldntopenthesolstonewindowopenxfordetails = solstone 창을 열지 못했습니다. 자세한 내용을 보려면 { $path } 파일을 여세요.

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = 브라우저를 열지 못했습니다. 다시 시도하거나, 평소 쓰는 주소에서 내 저널을 여세요.

linux.copy.couldntpauseintaketryagain = 수신을 일시 중지하지 못했습니다. 다시 시도하세요.

linux.copy.couldntreadthelogfilestryagain = 로그 파일을 읽지 못했습니다. 다시 시도하세요.

linux.copy.couldntreadthelogstryagain = 로그를 읽지 못했습니다. 다시 시도하세요.

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = solstone 앱의 상태를 읽지 못했습니다. 앱이 실행 중인지 확인한 다음 다시 시도하세요.

linux.copy.couldntreadyoursettingstryagainbeforemaking = 설정을 읽지 못했습니다. 변경하기 전에 다시 시도하세요.

linux.copy.couldntrestartthesolstoneappcheckthedetails = solstone 앱을 다시 시작하지 못했습니다. 세부 정보를 확인한 다음 다시 시도하세요.

linux.copy.couldntresumeintaketryagain = 수신을 재개하지 못했습니다. 다시 시도하세요.

linux.copy.couldntsaveactivityintaketryagain = 활동 수신 설정을 저장하지 못했습니다. 다시 시도하세요.

linux.copy.couldntsaveallyoursettingsyoureditsarestill = 설정을 모두 저장하지는 못했습니다. 수정한 내용은 여기에 그대로 있습니다. 다시 시도하세요.

linux.copy.couldntsavethecopytrysavingtoanotherfolder = 사본을 저장하지 못했습니다. 다른 폴더에 저장해 보세요.

linux.copy.couldntsaveyouranswertryagain = 답변을 저장하지 못했습니다. 다시 시도하세요.

linux.copy.couldntsaveyoursettingscheckthedetailsthent = 설정을 저장하지 못했습니다. 세부 정보를 확인한 다음 다시 시도하세요.

linux.copy.couldntstartthesolstoneappcheckthedetailsth = solstone 앱을 시작하지 못했습니다. 세부 정보를 확인한 다음 다시 시도하세요.

linux.copy.couldntverify = 확인하지 못했습니다

linux.copy.couldntverifyjournalso = 내 저널을 확인하지 못해 아무것도 연결되지 않았습니다. 다시 시도하거나 페어링 링크를 붙여넣으세요.

linux.copy.couldntworkoutthismarksotheresnothingtoco = 이 표식을 알아내지 못해 비교할 것이 없습니다. 현재 페어링을 계속 사용합니다.

linux.copy.couldntworkoutyourjournalsmarksotheresnot = 그 저널의 표식을 알아내지 못해 비교할 것이 없습니다. 내 저널에서 새 페어링 링크를 받은 다음 다시 시도하세요.

linux.copy.countwaitingsync = { $count }개 동기화 대기 중

linux.copy.d1 = 이 소스가 켜져 있는 동안 solstone 앱은 이 컴퓨터에서 찍은 스크린샷을 받으며, 내 저널은 각 스크린샷을 찍은 시각에 맞춰 분 단위로 보관합니다.

linux.copy.d10 = 일부 스크린샷 도구는 요청할 때만 저장하며, 저장하지 않은 스크린샷은 들어오지 않습니다.

linux.copy.d15 = 자세한 내용

linux.copy.d8 = 이 컴퓨터에서 스크린샷 폴더를 찾지 못했습니다. 스크린샷이 저장되는 폴더를 선택하세요.

linux.copy.d8pickertitle = 스크린샷이 저장되는 폴더 선택

linux.copy.desktopactivity = 데스크톱 활동

linux.copy.desktopactivityisonwheneverthesolstoneapptak = 데스크톱 활동은 solstone 앱이 화면을 받을 때면 켜져 있으며, 일시 중지하면 둘 다 일시 중지됩니다. solstone 앱은 앱에 공유한 앱 이름, 창 제목, 웹 주소, 활동 중이거나 활동이 없는 시간을 받으며, 그 모두가 내 저널에 들어갑니다.

linux.copy.doesthismatchyourjournal = 내 저널의 표식과 일치합니까?

linux.copy.drawcursor = 커서 표시

linux.copy.enterawholenumbergreaterthan0 = 0보다 큰 정수를 입력하세요.

linux.copy.foundjournalthiscomputer = 이 컴퓨터에서 내 저널을 찾았습니다

linux.copy.from = { $folder }에서

linux.copy.getafreshlink = 새 링크 받기

linux.copy.gethelp = 도움 받기

linux.copy.healthdetails = 상태 세부 정보

linux.copy.heldinvitechecking = 확인 중…

linux.copy.heldinvitediscard = 초대 버리기

linux.copy.heldinviteneedsupdatebody = 이 초대를 열려면 공유를 지원하는 더 새로운 버전의 내 저널이 필요합니다. 초대는 이 기기에 저장되어 있으므로 다시 받지 않아도 됩니다. 내 저널을 업데이트한 다음 다시 시도하세요.

linux.copy.heldinviteneedsupdatetitle = 내 저널에서 아직 이 초대를 열 수 없습니다

linux.copy.heldinvitenotreadybody = 내 저널을 아직 설정하거나 복원하고 있습니다. 초대는 이 기기에 저장되어 있으므로 다시 받지 않아도 됩니다. 내 저널에서 마친 다음 다시 시도하세요.

linux.copy.heldinvitenotreadytitle = 내 저널이 아직 준비되지 않았습니다

linux.copy.heldinvitestillneedsupdate = 방금 확인했습니다. 내 저널에서 여전히 이 초대를 열 수 없습니다.

linux.copy.heldinvitestillnotready = 방금 확인했습니다. 내 저널을 아직 설정하거나 복원하고 있습니다.

linux.copy.heldinviteunreachable = 지금은 내 저널을 확인하지 못했습니다. 초대는 여전히 이 기기에 저장되어 있습니다. 잠시 후 다시 시도하세요.

linux.copy.help = 도움말

linux.copy.helpreport = 문제 신고

linux.copy.intake = 수신

linux.copy.intakeisntrunning = 수신이 실행 중이 아닙니다.

linux.copy.intakeispauseduntilyouresume = 재개할 때까지 수신이 일시 중지된 상태입니다.

linux.copy.intakeisrunning = 수신이 실행 중입니다.

linux.copy.journal = 저널

linux.copy.journal3 = 내 저널

linux.copy.journaldetails = 저널 세부 정보

linux.copy.journallinkinvalidbody = 채팅에서 전체 링크를 복사한 다음 다시 여세요.

linux.copy.journallinkinvalidtitle = 올바르지 않은 저널 링크입니다.

linux.copy.journalneedsupdatebeforeit = 이 메모를 받으려면 먼저 내 저널을 업데이트해야 합니다. 메모는 이 컴퓨터에서 대기 중입니다.

linux.copy.journalsetupaction = 이 컴퓨터에 저널 설정

linux.copy.journalsetupfailed = 내 저널을 준비하지 못했습니다. 확인이 필요한 항목을 보려면 터미널에서 { $literal1 } 명령을 실행하세요.

linux.copy.journalsetupinbrowser = 브라우저에서 초기 설정을 마치세요.

linux.copy.journalsetupinstall = 저널 설치

linux.copy.journalsetupnotinstalled = 이 컴퓨터에 아직 저널이 설치되지 않았습니다.

linux.copy.journalsetupopenfailed = 내 저널이 준비되었지만 브라우저가 열리지 않았습니다. 초기 설정을 마치려면 터미널에서 { $literal1 } 명령을 실행하세요.

linux.copy.journalsetuppreparing = 내 저널 준비 중…

linux.copy.keepdesktopactivityonwhilepaused = 일시 중지 중에도 데스크톱 활동 계속 켜 두기

linux.copy.lastchecked = 마지막으로 확인한 시각

linux.copy.lastdelivery = 마지막 전달

linux.copy.lastdeliveryvalue = 마지막 전달: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = linux는 시크릿 창을 구분하지 않습니다.

linux.copy.mark = 표식

linux.copy.markunavailable = 표식을 사용할 수 없음

linux.copy.markunavailablesecond = 없음

linux.copy.moveit = 옮기기

linux.copy.movesolstonetmux = solstone for { $literal1 }를 이 앱으로 옮기시겠습니까?

linux.copy.needahandreachahumanwerehappytohelp = 도움이 필요하면 문의해 주세요. 기꺼이 도와드리겠습니다.

linux.copy.needattention = 확인 필요

linux.copy.needsattention = 확인 필요

linux.copy.newpairingcancelled = 새 페어링 취소됨

linux.copy.newpairingcancelledyourcurrentpairingstaysin = 새 페어링이 취소되었습니다. 현재 페어링을 계속 사용합니다.

linux.copy.nologfilesareavailableyettryagainafterusing = 아직 로그 파일이 없습니다. 앱을 사용한 뒤 다시 시도하세요.

linux.copy.norecentlogsareavailableyettryagainafterusi = 아직 최근 로그가 없습니다. 앱을 사용한 뒤 다시 시도하세요.

linux.copy.notpresented = 제시되지 · 않음

linux.copy.notesprogress = { $count ->
   *[other] 메모 { $found }개 중 { $sent }개가 내 저널에 있음
}

linux.copy.nothingthiscomputerhaskept = 이 컴퓨터가 보관한 것 중 이 링크를 통해 그 저널로 간 것은 하나도 없습니다. 잘못된 링크를 붙여넣었거나 무언가 잘못되었을 수 있습니다. 내 저널에서 새 페어링 링크를 받아 다시 시도하거나, { $literal1 } 주소로 이메일을 보내 주시면 도와드리겠습니다.

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = 직접 확인할 때까지 대기 중인 것은 아무것도 내 저널로 들어가지 않습니다.

linux.copy.noticealerts = 이 컴퓨터의 알림

linux.copy.noticealertsoff = 꺼져 있습니다. 데스크톱 세션으로 데스크톱 배너를 받으려면 켜세요.

linux.copy.noticealertson = 켜져 있습니다. 새 알림이 데스크톱 배너로 표시됩니다.

linux.copy.noticeapionly = 내 저널에서 알림 기록이 아직 준비되지 않았습니다. 여기에서 열려면 내 저널을 업데이트하세요.

linux.copy.noticedenied = 이 컴퓨터에서는 알림 기록을 열 수 없습니다.

linux.copy.noticeheadless = 데스크톱 없이 명령줄로 설치한 경우에는 배너가 표시되지 않습니다. 대신 내 저널에서 알림 기록을 여세요.

linux.copy.noticehistory = 알림 기록

linux.copy.noticehistorybody = 내 저널에 저장된 알림을 엽니다.

linux.copy.noticehistoryopen = 알림 기록 열기

linux.copy.noticelocked = 내 저널의 잠금을 해제한 다음 알림 기록을 다시 열어 보세요.

linux.copy.noticeportal = 일부 linux 데스크톱에서는 배너를 클릭해도 앱이 열리지 않습니다. 클릭해도 반응이 없으면 여기에서 알림 기록을 여세요.

linux.copy.noticesection = 알림

linux.copy.noticeunavailable = 이 세션에서 응답한 데스크톱 알림 서비스가 없습니다. 알림 기록은 여기에서 여전히 사용할 수 있습니다.

linux.copy.noticeunsupported = 내 저널에 아직 알림 기록 기능이 없습니다.

linux.copy.notpaired = 페어링되지 않음

linux.copy.notreachingyourjournalrightnow = 지금은 내 저널에 연결할 수 없음

linux.copy.notthisdevice = 이 기기에 없음

linux.copy.notyet = 아직 없음

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = 내 저널에 다른 기기에서 온 { $vault } 보관함이 이미 있습니다. 계속하면 두 기기의 변경 사항이 모두 내 저널에 들어갑니다.

linux.copy.obsidianwarningdate = 내 저널에 다른 기기에서 온 { $vault } 보관함이 이미 있습니다. 마지막 업데이트: { $date }. 계속하면 두 기기의 변경 사항이 모두 내 저널에 들어갑니다.

linux.copy.obsidianwarningdevice = 내 저널에 { $device }에서 온 { $vault } 보관함이 이미 있습니다. 계속하면 두 기기의 변경 사항이 모두 내 저널에 들어갑니다.

linux.copy.obsidianwarningdevicedate = 내 저널에 { $device }에서 온 { $vault } 보관함이 이미 있습니다. 마지막 업데이트: { $date }. 계속하면 두 기기의 변경 사항이 모두 내 저널에 들어갑니다.

linux.copy.off = 꺼짐

linux.copy.offmeansnonethreegoes = 꺼져 있으면 데스크톱에서 무엇을 하고 있든 세 가지 중 어느 것도 내 저널에 들어가지 않습니다.

linux.copy.ofinyourjournal = { $total }장 중 { $done }장이 내 저널에 있음

linux.copy.omittedbytes = { $count ->
   *[other] { $break }[{ $formatted }바이트 생략됨]{ $break }
}

linux.copy.on = 켜짐

linux.copy.openthenetworkappinyourjournalandgetapairi = 내 저널에서 네트워크 화면을 열고 페어링 링크를 받으세요.

linux.copy.openyourjournal = 내 저널 열기

linux.copy.otherfilesinstaywheretheyare = { $folder } 폴더에 있는 다른 파일은 원래 위치에 그대로 있습니다.

linux.copy.pairadevice = 기기 페어링

linux.copy.pairagain = 다시 페어링

linux.copy.pairing = 페어링 중…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = 페어링이 취소되었습니다. 준비되면 내 저널에서 새 페어링 링크를 받으세요.

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = 페어링하지 못했습니다. 내 저널에서 새 페어링 링크를 받아 다시 시도하세요.

linux.copy.pairinglink = 페어링 링크

linux.copy.partthisvaultcant = 이 보관함의 일부를 읽을 수 없습니다. 보관함 안에 있는 폴더의 권한을 확인하세요. 보관함의 나머지는 계속 내 저널에 들어갑니다.

linux.copy.pasteapairinglinkfromyourjournal = 내 저널에서 받은 페어링 링크를 붙여넣으세요.

linux.copy.pastepairinglink = 페어링 링크 붙여넣기

linux.copy.pause = 일시 중지

linux.copy.paused = 일시 중지됨

linux.copy.pausing = 일시 중지 중…

linux.copy.quit = solstone 끝내기

linux.copy.quitfailed = solstone 앱을 중지하지 못했습니다. 다시 시도하세요.

linux.copy.readinglogs = 로그 읽는 중…

linux.copy.readrecentlogs = 최근 로그 읽기

linux.copy.readsettingsagain = 설정 다시 읽기

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = 아래 로그를 읽은 다음 사본을 저장할지 선택하세요.

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = 지원 신고용 사본을 저장하기 전에 solstone 앱의 최근 로그를 읽어 보세요. 여기에서는 아무것도 전송되지 않습니다.

linux.copy.recentlogs = 최근 로그

linux.copy.restarting = 다시 시작 중…

linux.copy.restartneeded = 다시 시작 필요

linux.copy.restartthesolstoneapp = solstone 앱 다시 시작

linux.copy.resume = 재개

linux.copy.resuming = 재개 중…

linux.copy.s1 = 스크린샷

linux.copy.s10counting = 확인 중…

linux.copy.s10today = 오늘부터 시작

linux.copy.s11 = 얼마나 이전까지 가져올지 선택한 다음 가져오세요.

linux.copy.s12 = 스크린샷 수를 세지 못했습니다.

linux.copy.s14 = 이미 내 저널에 있는 스크린샷은 폴더에서 삭제해도 내 저널에 남습니다.

linux.copy.s15 = 이미 내 저널에 있는 것은 이 소스를 일시 중지하거나 꺼도 그대로 남습니다.

linux.copy.s16computer = 일시 중지된 동안 찍은 스크린샷은 들어오지 않습니다.

linux.copy.s17 = 이미 내 저널에 있는 스크린샷은 다시 가져오지 않습니다.

linux.copy.s19 = 내 저널로 전송 대기 중

linux.copy.s21 = 저널 업데이트를 기다리고 있습니다. 스크린샷은 이 컴퓨터에서 대기합니다.

linux.copy.s22 = 폴더

linux.copy.s23 = solstone 앱이 스크린샷으로 알아볼 수 있는 것만 들어옵니다.

linux.copy.s7 = 오늘 이전 항목

linux.copy.s9 = 스크린샷이 들어오기 전에 몇 장이 있는지 볼 수 있습니다.

linux.copy.saveacopy = 사본 저장…

linux.copy.savesettings = 설정 저장

linux.copy.saving = 저장하는 중…

linux.copy.savingcopy = 사본을 저장하는 중…

linux.copy.savingwritesexactlythepreviewabove = 저장하면 위의 미리보기가 그대로 저장됩니다.

linux.copy.screen = 화면

linux.copy.screenandaudioarepauseduntilyouresumedesktop = 재개할 때까지 화면과 오디오가 일시 중지된 상태입니다. 데스크톱 활동은 계속됩니다.

linux.copy.screenandaudiostillpausedesktopactivitykeeps = 이 설정을 켜면 일시 중지할 때 화면과 오디오는 중지되지만 데스크톱 활동은 계속 켜져 있습니다.

linux.copy.screenaudiodesktopactivity = 화면, 오디오 및 데스크톱 활동

linux.copy.screenintakeiswaiting = 화면 수신 대기 중

linux.copy.screenshotslookback76 = 지난 30일

linux.copy.screenshotslookback77 = 지난 6개월

linux.copy.screenshotslookback78 = 지난 1년

linux.copy.screenshotslookback79 = 전체

linux.copy.screenshotslookback80 = 오늘 이전 항목 가져오지 않음

linux.copy.screenshotsprogress = { $count ->
   *[other] 스크린샷 { $total }장 중 { $done }장이 내 저널에 있음
}

linux.copy.seconds = 초

linux.copy.segmentinterval = 구간 간격

linux.copy.settings = 설정

linux.copy.settingsactivityonlyhelp = 화면과 소리를 끄고 데스크톱 활동만 사용합니다.

linux.copy.settingssaved = 설정을 저장했습니다.

linux.copy.solstoneappcantread = solstone 앱이 이 보관함을 읽을 수 없습니다. 보관함 폴더가 그대로 있는지, 폴더가 있는 드라이브가 연결되어 있는지 확인하세요. 보관함에 접근할 수 없는 동안 내 저널에서 바뀌는 것은 없습니다.

linux.copy.solstoneappcouldntsave = solstone 앱이 이 보관함을 어디까지 처리했는지 저장하지 못했습니다. 이 컴퓨터에 남은 공간이 있는지 확인하세요.

linux.copy.solstoneappdidntfind = solstone 앱이 이 컴퓨터에서 보관함을 찾지 못했습니다. 대신 보관함 폴더를 선택하세요.

linux.copy.solstoneapptakesnotesone = solstone 앱은 이 컴퓨터에 있는 보관함 하나의 메모를 받습니다. 모든 메모가 내 저널에 들어가고, 그다음에는 변경되는 메모가 각각 들어갑니다. 보관함은 그대로 유지됩니다.

linux.copy.somenotescouldntgo = 일부 메모가 내 저널에 들어가지 못했습니다. solstone 앱이 다음에 시작될 때 다시 시도합니다.

linux.copy.somethingansweredinsteadjournal = 내 저널이 아닌 다른 것이 응답했습니다

linux.copy.somethingansweredthiscomputerat = { $address } 주소에서 이 컴퓨터에 응답한 것이 있지만, 이 컴퓨터와 페어링된 저널이 아닙니다. 지금 그 주소를 사용하는 다른 기기이거나, 신원이 초기화된 내 저널일 수 있습니다. "응답한 대상" 아래의 표식이 지금 내 저널에 표시되는 표식과 일치하면 이 컴퓨터를 다시 페어링하세요.

linux.copy.somethingansweredthiscomputerthrough = 릴레이를 통해 이 컴퓨터에 응답한 것이 있지만, 이 컴퓨터와 페어링된 저널이 아닙니다. 직접 연결했을 때보다 덜 확실합니다.

linux.copy.starting = 시작 중…

linux.copy.startpaused = 일시 중지 상태로 시작

linux.copy.startthesolstoneapp = solstone 앱 시작

linux.copy.statusunavailable = 상태를 확인할 수 없음

linux.copy.syncingjournal = 내 저널에 동기화하는 중…

linux.copy.takestmuxsessionsallit = 내 { $literal1 } 세션을 받으며, 그 모두가 내 저널에 들어갑니다. 이 컴퓨터에 { $literal1 } 프로그램이 있어야 하며, { $literal2 } 연결에서도 데스크톱 없이도 작동합니다.

linux.copy.terminal = 터미널

linux.copy.thatdoesntmatch = 일치하지 않습니다

linux.copy.thatfolderisntobsidian = 그 폴더는 { $literal1 } 보관함이 아니어서 solstone 앱이 추가하지 않았습니다. 보관함 자체의 폴더를 선택하세요.

linux.copy.thatfoldersnamecan = 그 폴더의 이름은 내 저널에서 보관함 이름으로 사용할 수 없습니다. 폴더 이름을 바꾼 다음 다시 시도하세요.

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = solstone 앱이 읽을 수 없는 페어링 링크입니다. 내 저널에서 새 페어링 링크를 받아 다시 시도하세요.

linux.copy.thefolderisntonthiscomputer = { $folder } 폴더가 더 이상 이 컴퓨터에 없습니다.

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[로그 미리보기가 제한되었습니다. 로그 텍스트가 더 있을 수 있습니다]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = 표식을 확인하는 동안 페어링이 변경되었습니다. 현재 표식을 살펴본 다음 확인하세요.

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = 페어링 시간이 끝났습니다. 내 저널에서 새 페어링 링크를 받은 다음 다시 시도하세요.

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = "활동만" 설정의 변경 사항은 다음에 solstone 앱이 시작될 때 적용됩니다.

linux.copy.thesolstoneappcannowconnecttoyourjournal = 이제 solstone 앱이 내 저널에 연결할 수 있습니다.

linux.copy.thesolstoneapphasntansweredyetcheckforades = solstone 앱이 아직 응답하지 않았습니다. 데스크톱 공유를 묻는 창이 있는지 확인한 다음, 상태를 확인하세요.

linux.copy.thesolstoneapprestartedwithyoursavedsettings = solstone 앱이 저장된 설정으로 다시 시작되었습니다.

linux.copy.thewindowcouldntstartopenxfordetails = 창을 시작하지 못했습니다. 자세한 내용을 보려면 { $path } 파일을 여세요.

linux.copy.thewindowcouldntstarttryopeningitagain = 창을 시작하지 못했습니다. 다시 열어 보세요.

linux.copy.thewindowneedsgtk46ornewercouldntloadits = 창에는 { $literal1 } 4.6 이상이 필요합니다. 데스크톱 라이브러리를 불러오지 못했습니다. 자세한 내용을 보려면 { $path } 파일을 여세요.

linux.copy.thisisjournal = 내 저널입니다

linux.copy.thismovessolstonetmuxinto = solstone for { $literal1 }를 이 앱으로 옮기며, 기존 앱은 완전히 중지됩니다. 기존 앱에서 아직 대기 중인 것은 이 앱을 통해 내 저널에 들어가고, 들어갈 수 없는 것은 이 컴퓨터에 남습니다. 이 앱이 아직 페어링되지 않았으면 solstone for { $literal1 }가 사용하는 저널과 페어링됩니다.

linux.copy.thisstartsthesolstoneappnow = 지금 solstone 앱을 시작합니다. 이 창을 여는 것만으로는 수신이 시작되지 않습니다.

linux.copy.thisstartsthesolstoneappnowandatsigninopen = 지금 solstone 앱을 시작하고, 로그인할 때도 시작합니다. 이 창을 여는 것만으로는 수신이 시작되지 않습니다.

linux.copy.toolargebring = 너무 커서 가져올 수 없음

linux.copy.tryagain = 다시 시도

linux.copy.turningthisoffstopsbringing = 이 소스를 끄면 변경 사항을 더 이상 가져오지 않습니다. 이미 내 저널에 있는 것은 그대로 남고, 대기 중인 것은 다시 켤 때까지 이 컴퓨터에 남아 있습니다.

linux.copy.turnoff = 끄기

linux.copy.unavailable = 사용할 수 없음

linux.copy.updateshow = 자동 업데이트가 켜져 있고 solstone 설치 프로그램이 이 컴퓨터에 앱과 저널을 둘 다 설정했으면, 앱은 내 저널과 함께 업데이트됩니다. 그렇지 않으면 --upgrade 플래그로 solstone 설치 프로그램을 다시 실행하세요.

linux.copy.updatesjournalversion = 저널 버전

linux.copy.usethisvault = 이 보관함 사용

linux.copy.vault = 보관함

linux.copy.vaultsthiscomputer = 이 컴퓨터의 보관함

linux.copy.vaultwiththisnameis = 같은 이름의 보관함이 이미 내 저널에 있습니다

linux.copy.versionvalue = 앱 버전: { $value }

linux.copy.viewdetails = 자세히 보기

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = solstone 앱의 응답을 기다리고 있습니다. 무엇을 공유할지 데스크톱에서 물으면 거기에서 선택하세요.

linux.copy.waitingforyoutoconfirmyourjournalsmark = 내 저널의 표식 확인을 기다리는 중

linux.copy.waitingjournalupdate = 저널 업데이트 대기 중

linux.copy.waitingreachjournal = 내 저널 연결 대기 중

linux.copy.waitingtosync = 동기화 대기 중

linux.copy.waitingvalue = 동기화 대기 중: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = 웹 주소(데스크톱 접근성 기능을 켭니다)

linux.copy.whatanswered = 응답한 대상

linux.copy.windowtitles = 창 제목

linux.copy.windowtitlesleftoutofdesktopactivity = 데스크톱 활동에서 제외한 창 제목

linux.copy.yesthisismyjournal = 예, 내 저널입니다

linux.copy.your = 내

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = 이 표식을 확인할 때까지 현재 페어링을 계속 사용합니다.

linux.copy.yourjournalnotsetupyet = 내 저널, 아직 설정되지 않음

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = 내 저널의 표식은 확인되었지만 solstone 앱을 다시 시작하지 못했습니다. 다시 시도하세요.

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = 내 저널의 표식은 확인되었지만 solstone 앱에 확인할 문제가 있습니다. 세부 정보를 확인한 다음 다시 시도하세요.

linux.copy.yourjournalsmarkunavailablerightnow = 내 저널의 표식, 지금은 사용할 수 없음

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = 설정은 저장되었지만 solstone 앱을 다시 시작하지 못했습니다. 다시 시도하세요.

linux.copy.yoursettingsaresavedrestartthesolstoneappto = 설정이 저장되었습니다. 지금 적용하려면 solstone 앱을 다시 시작하세요.

linux.copy.yoursettingschangedoutsidethiswindowreadthem = 설정이 이 창 밖에서 변경되었습니다. 저장하기 전에 설정을 다시 읽으세요.

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = 이 표식이 내 저널에 표시된 표식과 일치하지 않는다고 답했습니다. 현재 페어링을 계속 사용합니다. 내 저널에서 새 페어링 링크를 받으세요. 또는 { $literal1 } 주소로 이메일을 보내 주시면 도와드리겠습니다.

linux.desktop.anothercopyisalreadyrunning = solstone 앱의 다른 사본이 { $busname } 이름으로 이미 실행 중이어서 이 앱은 시작되지 않았습니다. 확인하려면 다음을 실행하세요: { $statuscommand }

linux.desktop.clipboardcommandexitedunsuccessfully = 클립보드 명령이 실패한 상태로 종료되었습니다

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = 내 저널을 열지 못했습니다. solstone 앱이 다시 연결될 때까지 기다린 다음 다시 시도하세요.

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = 복사하지 못했습니다. 버전을 선택해 복사하려면 `{ $literal1 } about` 명령을 실행하세요.

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = { $value1 } 프로그램이 없어 복사하지 못했습니다. 이 프로그램을 설치하거나, `{ $literal1 } about` 명령을 실행해 버전을 선택하고 복사하세요.

linux.desktop.observercommandmustberoutedbytherunloopowne = observer 명령은 실행 루프를 소유한 구성 요소를 거쳐야 합니다

linux.doctor.cantreachyourdesktopxlogoutandbackintore = 데스크톱에 연결할 수 없습니다({ $value1 }). 복원하려면 데스크톱에서 로그아웃했다가 다시 로그인하세요

linux.doctor.couldnotreachthesessionbustocheckthepaneli = 세션 버스에 연결하지 못해 패널 아이콘을 확인할 수 없습니다

linux.doctor.couldnotreadloginsessionsx = 로그인 세션을 읽지 못했습니다: { $error }

linux.doctor.couldnotstarttheprobex = 점검을 시작하지 못했습니다: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = { $literal1 } 설정되지 않음. { $literal3 } 그래픽 세션에서 { $literal2 } 명령을 시작하세요

linux.doctor.failedcount = { $count ->
   *[other] 실패 { $count }건
}

linux.doctor.followingsessionxwayland = { $session } 세션에 맞춰 작동 중(wayland)

linux.doctor.followingsessionxx11onx = { $session } 세션에 맞춰 작동 중({ $display } 디스플레이의 x11)

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 }: 확장 프로그램이 필요합니다. { $literal2 } 명령을 실행하세요

linux.doctor.gstreamerelements = { $count ->
   *[other] { $literal1 } 요소 없음: { $elements }. { $literal2 } 및 good/base 플러그인 패키지를 설치하세요
}

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = { $literal1 } 초기화 실패: { $error }. { $literal1 } 1.x 버전을 설치하세요

linux.doctor.label.desktopsession = 데스크톱 세션

linux.doctor.label.fail = 실패

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = 없음

linux.doctor.label.ok = 정상

linux.doctor.label.panelicon = 패널 아이콘

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = 세션 유형

linux.doctor.label.synchealth = 동기화 상태

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = 경고

linux.doctor.label.windows = 앱 창

linux.doctor.label.x11capture = x11 화면 소스

linux.doctor.nodesktopsessionofyoursonthis = 이 컴퓨터에 내 데스크톱 세션이 없습니다. 화면과 오디오에는 데스크톱 세션이 필요합니다

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = 이 컴퓨터에 내 데스크톱 세션이 없습니다. 여기에 로그인할 때까지 화면과 오디오는 대기합니다(원격으로 로그인한 세션은 해당하지 않습니다)

linux.doctor.notapplicablenognomeshellonthesessionbus = 해당 없음(세션 버스에 { $literal1 } Shell 없음)

linux.doctor.notapplicablenox11display = 해당 없음({ $literal1 } 디스플레이 없음)

linux.doctor.notapplicablewaylandsession = 해당 없음(wayland 세션)

linux.doctor.notregisterednotneededonx11usingximagesrc = 등록되지 않음. { $literal1 }에서는 필요하지 않음({ $literal2 } 사용)

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = 정상{ $ws1 }브라우저 등록{ $ws2 }       chrome, chromium, edge 및 firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = 정상{ $ws1 }firefox (snap){ $ws2 }solstone 앱을 시작하도록 허용됨

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = 정상{ $ws1 }firefox (snap){ $ws2 }solstone 앱을 시작하도록 허용할지 한 번 묻습니다

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = { $literal1 } 서비스가 세션 버스에 등록되지 않았습니다. { $literal2 } 서비스를 설치하거나 시작하세요

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = { $literal1 } 서비스가 세션 버스에 등록되어 있습니다

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = pipewiresrc, vp8enc, webmmux 사용 가능

linux.doctor.probepanickedinspectservicelogsandretry = 점검 중 패닉이 발생했습니다. 서비스 로그를 살펴본 다음 다시 시도하세요

linux.doctor.pulseaudiocompatibleserverreachable = { $literal1 } 호환 서버에 연결 가능

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = { $literal1 } 호환 서버에 연결할 수 없습니다: { $error }. { $literal2 } Pulse 또는 { $literal1 } 서버를 시작하세요

linux.doctor.screenaudioanddesktopactivityareoff = 화면, 오디오 및 데스크톱 활동이 꺼져 있습니다

linux.doctor.sessionbusprobefailedxstartagraphicalsession = 세션 버스 연결 점검 실패: { $error }. 그래픽 세션을 시작하고 { $literal1 } 패키지가 설치되어 있는지 확인하세요

linux.doctor.sessionbusunreachablexstartagraphicalsession = 세션 버스에 연결할 수 없습니다: { $error }. 그래픽 세션을 시작하고 { $literal1 } 패키지가 설치되어 있는지 확인하세요

linux.doctor.summary = { $ws1 }doctor: 검사 10개, { $failed }, { $warnings }

linux.doctor.systemctlusernotreachableruninsideasystemdus = { $literal1 } 명령으로 연결할 수 없습니다. systemd 사용자 세션 안에서 실행하세요

linux.doctor.systemctlusernotreachablexruninsideasystemd = { $literal1 } 명령으로 연결할 수 없습니다: { $error }. systemd 사용자 세션 안에서 실행하세요

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = { $literal1 } 확장 프로그램이 설치되어 있지만 꺼져 있습니다. { $literal2 } 명령을 실행하세요

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = { $literal1 } 확장 프로그램이 켜져 있지만 아직 패널 아이콘이 없습니다. 계속 없으면 데스크톱에서 로그아웃했다가 다시 로그인하세요

linux.doctor.thepaneliconextensionisinstalledlogoutandba = 패널 아이콘 확장 프로그램이 설치되었습니다. 마치려면 데스크톱에서 로그아웃했다가 다시 로그인하세요

linux.doctor.thisdesktopcanshowthepanelicon = 이 데스크톱에서 패널 아이콘을 표시할 수 있습니다

linux.doctor.timedoutafter2schecktheuserdbussessionand = 2초가 지나 시간이 초과되었습니다. 사용자 D-Bus 세션과 { $literal1 } 서비스를 확인하세요

linux.doctor.unrecognizedsessiontypexwaylandorx11required = 인식할 수 없는 세션 유형: '{ $value }'. { $literal1 } 또는 { $literal2 } 세션이 필요합니다

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = 경고{ $ws1 }  브라우저 등록{ $ws2 }       { $value1 } 등록이 없거나 최신이 아닙니다. 다시 만들려면 solstone 앱을 시작하세요

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = 경고{ $ws1 }  chromium (snap){ $ws2 }solstone 앱에 연결할 수 없습니다. snap으로 설치한 chromium에는 이 앱을 시작할 방법이 없습니다. chrome, edge 또는 firefox를 사용하세요

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = 경고{ $ws1 }  firefox (snap){ $ws2 }solstone 앱을 시작하도록 허용할지 한 번 묻습니다. doctor가 그때의 답을 읽지 못했습니다

linux.doctor.warnfirefoxsnaprefusedaskagain = 경고{ $ws1 }  firefox (snap){ $ws2 }firefox가 solstone 앱을 시작하지 못하게 데스크톱에서 직접 거부했으므로, firefox에서는 아무것도 받지 않습니다. 다시 묻게 하려면 다음을 실행하세요:{ $ws3 }{ $command }

linux.doctor.warningcount = { $count ->
   *[other] 경고 { $count }건
}

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = 경고{ $ws1 }  { $id }{ $ws1 }flatpak 안에서는 solstone 앱에 연결할 수 없습니다. flatpak 밖에 설치한 chrome, edge 또는 firefox를 사용하세요

linux.doctor.wayland = wayland

linux.doctor.windows.ok = glow, 타일, 저널 창 검사를 통과했습니다

linux.doctor.windows.other = glow, 타일, 저널 창을 열 수 있는지 doctor가 알아내지 못했습니다. 도움을 받으려면 { $url } 사이트를 방문하세요

linux.doctor.windows.otherjournal = 저널 창을 열 수 있는지 doctor가 알아내지 못했습니다. 도움을 받으려면 { $url } 사이트를 방문하세요

linux.doctor.windows.othertiles = glow와 타일을 열 수 있는지 doctor가 알아내지 못했습니다. 도움을 받으려면 { $url } 사이트를 방문하세요

linux.doctor.x11randrandximagesrcavailable = { $literal1 } RandR 및 { $literal2 } 사용 가능

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = { $literal1 } RandR 기능을 사용할 수 없습니다: { $error }. { $literal2 } 값과 X 서버의 RandR 지원을 확인하세요

linux.doctor.x11usingximagesrccapture = x11({ $literal1 } 사용)

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 }. { $literal1 } 서비스가 실행 중인지 확인하세요

linux.doctor.xdgsessiontypenotsetwaylandor = { $literal1 } 설정되지 않음. { $literal2 } 또는 { $literal3 } 필요

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = { $literal1 } 없음. { $literal2 } good 플러그인 패키지를 설치하세요

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = 내 데스크톱 세션이 화면 맨 앞에 있지 않습니다. 맨 앞에 올 때까지 화면과 오디오는 대기합니다

linux.export.savingfromjournal = 내 저널의 사본을 저장하고 있습니다.

linux.folders.addfolder = 폴더 추가

linux.folders.addfolderplus = + 폴더 추가

linux.folders.allfolders = 모든 폴더

linux.folders.alreadyadded = { $folder } 폴더는 이미 추가되어 있습니다.

linux.folders.backfillstatus = 이전 날짜는 최근 날짜보다 나중에 처리됩니다. 내 저널의 상태 화면에서 진행 상황을 확인하세요.

linux.folders.bringinmany = 항목 { $count }개 가져오기

linux.folders.bringinolder = 이전 파일 가져오기

linux.folders.bringinone = 항목 1개 가져오기

linux.folders.cantreadmany = 파일 { $count }개를 읽지 못했습니다.

linux.folders.cantreadone = 파일 1개를 읽지 못했습니다.

linux.folders.checkingfolder = 이 폴더 확인 중…

linux.folders.chooseatleastone = 가져올 종류를 하나 이상 선택하세요.

linux.folders.choosefolder = 폴더 선택

linux.folders.cli = 폴더: { $state }

linux.folders.estdays = { $count ->
   *[other] { $display }일
}

linux.folders.estgloss = 5분 안에 변경된 파일들은 한 구간에 함께 들어갑니다. 세부 정보만 들어오는 파일에는 생각이 쓰이지 않습니다.

linux.folders.estheading = 내 저널의 예상 작업량

linux.folders.estoffline = 내 저널이 오프라인인 동안에는 저널의 예상치를 볼 수 없습니다. 그래도 확인할 수 있으며, 파일은 이 컴퓨터에서 대기합니다.

linux.folders.estsegments = { $count ->
   *[other] 구간 약 { $display }개
}

linux.folders.estthoughts = { $count ->
   *[other] 생각 약 { $display }개
}

linux.folders.facetheading = 패싯(선택 사항)

linux.folders.facethelpactive = 이 폴더의 새 구간은 { $facet } 패싯에 들어갑니다.

linux.folders.facethelpnone = 이 폴더의 모든 구간에 추가할 패싯을 선택하세요.

linux.folders.facethelpsetup = 이 폴더의 모든 구간은 { $facet } 패싯에 들어갑니다.

linux.folders.facetjournalupdate = 패싯을 선택하려면 내 저널을 업데이트하세요.

linux.folders.facetnone = 없음

linux.folders.facetoffline = 내 저널이 오프라인인 동안에는 패싯을 사용할 수 없습니다.

linux.folders.facetunpaired = 패싯을 선택하려면 저널을 연결하세요.

linux.folders.fallbackmany = 파일 { $count }개의 내용을 추가하지 못해 세부 정보만 들어왔습니다.

linux.folders.fallbackone = 파일 1개의 내용을 추가하지 못해 세부 정보만 들어왔습니다.

linux.folders.finishsetup = { $folder } 폴더 설정을 마치세요.

linux.folders.intro = 이 소스가 켜져 있는 동안 solstone 앱은 선택한 폴더의 변경 사항을 받아 5분 단위 구간으로 내 저널에 추가합니다.

linux.folders.journalupdate = 저널 업데이트를 기다리고 있습니다. 변경 사항은 이 컴퓨터에서 대기합니다.

linux.folders.kind.documents = 문서

linux.folders.kind.documents.desc = PDF와 더 긴 문서. 저장 없이 한 시간이 지나면 수정본이 들어옵니다.

linux.folders.kind.notes = 메모

linux.folders.kind.notes.desc = Markdown 및 텍스트 메모. 편집하는 대로 변경 사항이 들어옵니다.

linux.folders.kind.other = 기타 파일(이름과 세부 정보만)

linux.folders.kind.other.desc = 설치 프로그램, 오디오, 동영상 및 기타 파일. 이름, 크기, 파일 세부 정보만 들어오고 파일 내용은 절대 들어오지 않습니다.

linux.folders.kind.photos = 사진

linux.folders.kind.photos.desc = 사진 및 기타 이미지.

linux.folders.kind.screenshots = 스크린샷

linux.folders.kind.screenshots.desc = 이 폴더에 저장된 스크린샷.

linux.folders.kind.transcripts = 전사문

linux.folders.kind.transcripts.desc = 자막과 저장된 전사문.

linux.folders.kindsgoingforward = 종류를 변경하면 앞으로 들어오는 항목부터 적용됩니다. 이미 내 저널에 있는 것은 그대로 남습니다.

linux.folders.label = 폴더

linux.folders.many = 폴더 { $count }개

linux.folders.missing = { $folder } 폴더가 더 이상 이 컴퓨터에 없습니다.

linux.folders.mount.confirmaction = 이 마운트에서 읽기

linux.folders.mount.confirmempty = 이렇게 하면 solstone 앱이 이 마운트된 드라이브에서 선택 사항에 맞을 수 있는 이 폴더의 파일을 읽고(이때 네트워크를 통해 파일이 다운로드될 수 있습니다), 맞는 파일을 내 저널에 추가할 수 있습니다. 선택한 종류와 기간에 맞을 수 있는 파일만 한 번에 몇 개씩 읽습니다. solstone 앱은 파일이 내 저널에 들어가는 즉시 해당 임시 사본을 삭제하지만, 마운트가 자체적으로 캐시한 사본은 마운트가 지울 때까지 남습니다.

linux.folders.mount.confirmsize = { $count ->
   *[other] 이렇게 하면 solstone 앱이 이 마운트된 드라이브에서 파일 { $formatted }개(약 { $size })를 읽고(이때 네트워크를 통해 다운로드될 수 있습니다), 맞는 파일을 내 저널에 추가할 수 있습니다. 선택한 종류와 기간에 맞을 수 있는 파일만 한 번에 몇 개씩 읽습니다. solstone 앱은 파일이 내 저널에 들어가는 즉시 해당 임시 사본을 삭제하지만, 마운트가 자체적으로 캐시한 사본은 마운트가 지울 때까지 남습니다.
}

linux.folders.mount.confirmtitle = 이 마운트된 드라이브에서 파일을 읽으시겠습니까?

linux.folders.mount.heading = 이 마운트된 드라이브의 파일

linux.folders.mount.holdbackoff = { $count ->
   *[other] 파일 { $formatted }개({ $size })가 읽기 오류 후 다시 시도하려고 대기 중입니다.
}

linux.folders.mount.holdmetered = { $count ->
   *[other] 파일 { $formatted }개({ $size })가 데이터 제한이 없는 연결을 기다리고 있습니다.
}

linux.folders.mount.holdpowersaver = { $count ->
   *[other] 절전 모드가 꺼질 때까지 파일 { $formatted }개({ $size })가 대기 중입니다.
}

linux.folders.mount.holdsleeping = { $count ->
   *[other] 이 컴퓨터가 잠자기 상태에서 깨어날 때까지 파일 { $formatted }개({ $size })가 대기 중입니다.
}

linux.folders.mount.offnote = 마운트된 드라이브의 파일을 읽으면 네트워크를 통해 파일이 다운로드될 수 있으므로, solstone 앱은 이 설정을 켤 때까지 마운트에서 파일을 읽지 않습니다.

linux.folders.mount.onnote = 선택한 종류와 기간에 맞을 수 있는 파일만 한 번에 몇 개씩 읽습니다. 마운트가 자체적으로 캐시한 사본은 마운트가 지울 때까지 남습니다.

linux.folders.mount.previewoff = { $count ->
   *[other] 읽기가 꺼져 있어 이 마운트된 드라이브의 파일 { $formatted }개({ $size })는 아직 들어올 수 없습니다.
}

linux.folders.mount.previewon = { $count ->
   *[other] 이 마운트된 드라이브에서 읽을 파일 { $formatted }개({ $size })가 포함됩니다.
}

linux.folders.mount.reading = { $count ->
   *[other] 이 마운트된 드라이브에서 파일 { $formatted }개({ $size })를 읽고 있습니다.
}

linux.folders.mount.toggle = 이 마운트된 드라이브에서 파일 읽기

linux.folders.mount.waitingoff = { $count ->
   *[other] 이 마운트된 드라이브에서 읽기가 꺼져 있어 파일 { $formatted }개({ $size })가 대기 중입니다.
}

linux.folders.needattentionmany = 폴더 { $count }개 확인 필요

linux.folders.norepeat = 이미 내 저널에 있는 항목은 다시 가져오지 않습니다.

linux.folders.nothinguntilconfirm = 직접 확인할 때까지 이 폴더에서는 아무것도 들어오지 않습니다.

linux.folders.off = 이 폴더는 꺼져 있습니다. 이미 내 저널에 있는 것은 그대로 남습니다.

linux.folders.oncount = { $count ->
   *[other] { $count }개 켜짐
}

linux.folders.oneintro = 이 소스가 켜져 있는 동안 solstone 앱은 { $folder } 폴더의 변경 사항을 받아 5분 단위 구간으로 내 저널에 추가합니다.

linux.folders.openfolder = { $folder } 폴더 열기

linux.folders.otheroff = 선택한 종류만 내 저널에 들어갑니다. 그런 파일이 너무 크거나 읽을 수 없으면 이름과 세부 정보만 들어갑니다.

linux.folders.otheron = 인식할 수 없는 파일 형식을 포함해 선택한 종류에 속하지 않는 파일은 이름과 세부 정보만 내 저널에 들어갑니다. 선택한 종류의 파일이라도 너무 크거나 읽을 수 없으면 이름과 세부 정보로 들어옵니다.

linux.folders.overlapbody = 두 곳에 모두 있는 파일은 내 저널에 두 번 들어올 수 있습니다. 다른 폴더를 선택하거나, 그래도 이 폴더를 사용할 수 있습니다.

linux.folders.overlapchoose = 다른 폴더 선택

linux.folders.overlapfact.folder = { $name } 폴더와 겹칩니다.

linux.folders.overlapfact.obsidian = Obsidian 보관함({ $name })과 겹칩니다.

linux.folders.overlapfact.screenshots = 스크린샷 폴더({ $name })와 겹칩니다.

linux.folders.overlapheading.folder = 이 폴더는 { $name } 폴더와 겹칩니다.

linux.folders.overlapheading.obsidian = 이 폴더는 Obsidian 보관함({ $name })과 겹칩니다.

linux.folders.overlapheading.screenshots = 이 폴더는 스크린샷 폴더({ $name })와 겹칩니다.

linux.folders.overlapoverride = 그래도 이 폴더 사용

linux.folders.pageprogresscount = { $count ->
   *[other] 항목 { $total }개 중 { $done }개가 내 저널에 있음
}

linux.folders.pausedcomputer = 변경 사항은 이 컴퓨터에서 대기합니다.

linux.folders.pausedcount = { $count ->
   *[other] { $count }개 일시 중지됨
}

linux.folders.pausedfolder = 이 폴더의 동기화를 직접 일시 중지했습니다. 변경 사항은 재개할 때까지 이 컴퓨터에서 대기합니다.

linux.folders.photos.chooseinjournal = 가져올 내용 선택

linux.folders.photos.chooseolderinjournal = 내 저널에서 이전 사진 선택

linux.folders.photos.exportgeneric = 사진 내보내기 파일로 보입니다. 자세한 내용은 내 저널을 열어 확인하세요.

linux.folders.photos.exporttakeout = Google 테이크아웃 내보내기 파일로 보입니다. 자세한 내용은 내 저널을 열어 확인하세요.

linux.folders.photos.futureonlynote = 앞으로 추가되는 새 사진에 적용됩니다. 이전 사진은 스캔하여 내 저널에서 선택하지 않는 한 그대로 있습니다.

linux.folders.photos.heading = 이 폴더의 사진

linux.folders.photos.interpretation = 이 폴더의 종류

linux.folders.photos.interpretationnote = 개인 사진 모음에서는 내 저널이 이 폴더의 날짜가 있는 사진 중에서 선택합니다. 혼합 폴더에서는 날짜가 있고 긍정적인 평점, 캡션 또는 키워드가 있는 사진이거나 내 저널에서 직접 포함한 사진이 아니면 제외됩니다.

linux.folders.photos.keeporiginals = 원본 사진 파일 보관

linux.folders.photos.keeporiginalsnote = 기본적으로 선택된 사진의 작은 사본이 들어옵니다. 이 옵션을 켜면 앞으로 새로 선택되는 사진의 원본 파일(지원되는 형식, 최대 64 MB)을 보관합니다. 이미 내 저널에 있는 사진은 그대로 있습니다.

linux.folders.photos.mixed = 혼합 폴더

linux.folders.photos.openjournal = 내 저널에서 열기

linux.folders.photos.personal = 개인 사진 모음

linux.folders.photos.scanolder = 이전 사진 스캔

linux.folders.photos.setupintro = solstone 앱이 먼저 사진 세부 정보를 스캔하여 내 저널이 이곳에 몇 장이 있는지 셀 수 있게 합니다. 조건에 맞는 새 사진은 앞으로 들어오고, 이전 사진은 내 저널에서 얼마나 이전까지 가져올지 선택할 때까지 그대로 있습니다.

linux.folders.photos.spanactivityonly = 이 범위는 이 폴더의 나머지 모든 항목에 적용됩니다. 이전 사진은 그대로 있습니다.

linux.folders.photos.status = { $count ->
   *[other] 선택된 사진 { $selected }장 중 { $inJournal }장이 내 저널에 있음
}

linux.folders.photos.statuschoose = 스캔이 완료되었습니다. 내 저널을 열어 개수를 보고 들어올 항목을 선택하세요.

linux.folders.photos.statusinjournal = { $count ->
   *[other] 내 저널에 있는 사진 { $display }장
}

linux.folders.photos.statusnewonlyolder = 새 사진을 기다리고 있습니다. 내 저널을 열어 개수를 보고 이전 사진을 선택하세요.

linux.folders.photos.statusnone = 아직 선택된 사진이 없습니다.

linux.folders.photos.statusolderscanned = 이전 사진을 스캔했습니다. 내 저널을 열어 개수를 보고 얼마나 이전까지 가져올지 선택하세요.

linux.folders.photos.statusoriginals = { $count ->
   *[other] 원본 파일 { $display }개 선택됨
}

linux.folders.photos.statuspaused = 사진 선택이 일시 중지되었습니다. 들어오는 사진이 없습니다.

linux.folders.photos.statusscanning = 사진 세부 정보 스캔 중… 스캔하는 동안에는 사진이 들어오지 않습니다.

linux.folders.photos.statusscanpaused = 사진 스캔이 일시 중지되었습니다. 세부 정보 스캔을 마치려면 재개하세요.

linux.folders.photos.statusundated = { $count ->
   *[other] 촬영 날짜가 없는 사진 { $display }장. 내 저널에서 검토하세요.
}

linux.folders.photos.statuswaitingnew = 새 사진을 기다리고 있습니다.

linux.folders.photos.unavailablecount = { $count ->
   *[other] 사진 { $display }장을 사용할 수 없음
}

linux.folders.photos.useselection = 내 저널과 함께 사진 선택

linux.folders.photos.useselectionoff = 기존 사진은 그대로 있습니다. 이 옵션을 켜면 앞으로 추가되는 새 사진에만 적용됩니다.

linux.folders.photos.useselectionon = solstone 앱이 전체 파일을 읽기 전에 사진 세부 정보를 읽어, 내 저널이 가져올 사진을 선택할 수 있게 합니다.

linux.folders.photos.waitingdevice = { $count ->
   *[other] 이 컴퓨터에서 사진 { $display }장 대기 중
}

linux.folders.preview = 미리보기

linux.folders.previewcontentcount = { $count ->
   *[other] 내용까지 들어오는 파일 { $display }개({ $size })
}

linux.folders.previewfailed = 이 폴더를 읽지 못해 안에 있는 항목 수를 세지 못했습니다.

linux.folders.previewmetacount = { $count ->
   *[other] 기타 파일 { $display }개(세부 정보만)
}

linux.folders.previewspancount = { $count ->
   *[other] 항목 { $display }개 · { $start }~{ $end }
}

linux.folders.previewzero = 선택한 기존 항목 0개

linux.folders.refused = solstone 앱이 이 폴더를 열 수 없습니다. 다른 폴더를 선택하세요.

linux.folders.remove = 폴더 제거

linux.folders.removebody = 이 폴더에서 더 이상 아무것도 내 저널에 들어가지 않습니다. 이미 내 저널에 있는 것은 그대로 남으며, { $folder } 폴더에서 바뀌는 것은 없습니다.

linux.folders.removeheading = solstone 앱에서 { $folder } 폴더를 제거하시겠습니까?

linux.folders.scopenote = 하위 폴더를 포함합니다. 완료되지 않은 다운로드는 완료될 때까지 대기하고, 숨겨진 파일은 건너뜁니다.

linux.folders.startfromtoday = 오늘부터 시작

linux.folders.stays = 폴더에서 파일을 삭제하거나, 폴더를 일시 중지하거나 꺼도 이미 내 저널에 있는 것은 그대로 남습니다.

linux.folders.tileprogresscount = { $count ->
   *[other] { $folder } · { $total }개 중 { $display }개가 내 저널에 있음
}

linux.folders.two = { $first }, { $second }

linux.folders.unmounted = { $folder } 폴더가 지금 마운트되어 있지 않습니다.

linux.folders.unpaired = 변경 사항은 저널을 연결할 때까지 이 컴퓨터에서 대기합니다.

linux.folders.unreadable = { $folder } 폴더를 읽을 수 없습니다.

linux.folders.waiting = { $count }개 동기화 대기 중

linux.folders.whatcomesin = 들어오는 항목

linux.glow.close.a11y = glow 닫기

linux.glow.editor.placeholder.a11y = 입력한 생각

linux.glow.guide.desktop.body = 음성 모드에서는 마이크가 켜져 있으며, 공유하는 내용은 곧바로 내 저널에 들어갑니다. glow는 내 저널에 내 목소리를 알려 주기도 합니다.

linux.glow.guide.desktop.cta = 확인

linux.glow.guide.desktop.title = glow 작동 방식

linux.glow.guide.footer.desktop = 입력하면 마이크가 음소거됩니다. 다른 창으로 전환하거나, 창을 최소화하거나, 화면을 잠가도 glow가 끝납니다.

linux.glow.guide.motion.pause.a11y = 애니메이션 일시 중지

linux.glow.guide.motion.play.a11y = 애니메이션 재생

linux.glow.guide.tile.finish.caption.winlinux = Esc, Ctrl+W 또는 오른쪽 위에 마우스를 올리면 나오는 ×

linux.glow.guide.tile.finish.title = 마치기

linux.glow.guide.tile.open.caption.linux = 앱에서 Ctrl+G · 트레이 또는 glow 설정

linux.glow.guide.tile.open.title = glow 열기

linux.glow.guide.tile.type.caption.desktop = 가운데 클릭 또는 입력 시작

linux.glow.guide.tile.type.title = 대신 입력하기

linux.glow.guide.tile.voice.caption.winlinux = 가장자리 클릭 또는 Ctrl+Shift+M

linux.glow.guide.tile.voice.title = 음성으로 돌아가기

linux.glow.home.action.hint.desktop = 말하거나 내 저널에 입력할 수 있는 비공개 공간을 엽니다

linux.glow.menu.item = glow 열기

linux.glow.mode.type.a11y = 입력으로 전환

linux.glow.mode.voice.a11y = 음성으로 전환

linux.glow.name = glow

linux.glow.settings.guide.button = glow 작동 방식 보기

linux.glow.settings.inputs.heading = 입력 장치

linux.glow.settings.mic.default = 시스템 기본값

linux.glow.settings.mic.label = 마이크

linux.glow.settings.mic.listfailed = 마이크 목록을 불러오지 못했습니다

linux.glow.settings.mic.none = 마이크를 찾을 수 없습니다

linux.glow.settings.mic.selectedmissing = { $name } 연결되지 않음

linux.glow.settings.savefailed = glow 설정을 저장하지 못했습니다. 잠시 후 다시 시도하세요.

linux.glow.settings.scene.garden = 정원

linux.glow.settings.scene.heading = 배경

linux.glow.settings.scene.stars = 별

linux.glow.settings.sensitivity.heading = 음성 감도

linux.glow.settings.sensitivity.help = 작은 목소리에 배경이 얼마나 강하게 반응하는지 정합니다.

linux.glow.settings.sensitivity.reset = 3x로 초기화

linux.glow.state.cantopenhere = 아직 이 컴퓨터에서 glow를 열 수 없습니다. 해결 방법 보기

linux.glow.state.miclost = 마이크 연결 끊김 · 입력으로 전환됨

linux.glow.state.micmissing = 마이크를 찾을 수 없음 · 입력만 가능

linux.glow.state.micselectedmissing = 선택한 마이크가 연결되지 않음 · 입력만 가능

linux.glow.state.micunavailable = 마이크를 사용할 수 없음 · 입력만 가능

linux.glow.state.notready = 이 기기에서는 glow가 아직 준비되지 않았습니다. 내 저널에서 필요한 것을 받아 설정을 마쳐야 합니다.

linux.glow.state.notready.retry = 다시 시도

linux.glow.state.openfailed = 지금은 glow를 열지 못했습니다. 잠시 후 다시 시도하세요.
linux.glow.state.nolock = glow를 열 수 없음: 화면 잠금을 확인할 수 없습니다. 자세히 보기
linux.glow.state.nolock.details = 지원용 세부 정보:
linux.glow.state.nolock.explain = glow는 앱이 화면이 잠겼는지 알 수 있을 때만 열립니다. 화면을 잠그면 닫혀야 하기 때문입니다. 이 컴퓨터에서는 앱이 이를 알아낼 수 없었습니다. 도움을 받으려면 { $url } 사이트를 방문하세요.
linux.glow.state.nolock.notice = 앱이 화면이 언제 잠기는지 알 수 없어서 glow를 열 수 없습니다. 자세한 내용을 보려면 solstone 앱을 열고 glow를 선택하세요.

linux.glow.state.savefailed.generic = 이 기기에 glow를 저장하지 못했습니다. 잠시 후 다시 시도하세요.

linux.glow.state.savefailed.storagefull = 저장 공간이 가득 차서 glow를 저장하지 못했습니다. 이 기기의 공간을 확보한 다음 다시 시도하세요.

linux.glow.state.sendconflict = glow 하나를 내 저널에 추가하지 못해 이 기기에 남아 있습니다.

linux.home.addmoresub = 이 컴퓨터, 내 저널, 가져오기

linux.home.allpausedcount = { $count ->
   *[other] 일시 중지됨({ $display })
}

linux.home.allrunningcount = { $count ->
   *[other] 백그라운드에서 실행 중({ $display })
}

linux.home.discoverynotnow = 지금 안 함

linux.home.discoveryobsidianheading = 이 컴퓨터에서 찾음: Obsidian

linux.home.discoveryobsidianmany = { $count ->
   *[other] 사용할 수 있는 보관함이 { $display }개 있습니다. 메모를 내 저널로 가져올 보관함을 하나 선택하세요.
}

linux.home.discoveryobsidianone = { $vault } 보관함의 메모를 내 저널로 가져오려면 Obsidian을 설정하세요.

linux.home.discoveryturnon = 설정

linux.home.pausedcount = { $count ->
   *[other] { $display }개 일시 중지됨
}

linux.home.runningcount = { $count ->
   *[other] { $display }개 백그라운드에서 실행 중
}

linux.home.runningpausedpair = { $running }, { $paused }

linux.home.tile.a11y.hint = 이 타일을 엽니다

linux.home.tile.a11y.kind = 타일

linux.home.tile.a11y.moved = { $count }개 중 { $position }번째로 옮김

linux.home.tile.menu.earlier = 앞으로 옮기기

linux.home.tile.menu.later = 뒤로 옮기기

linux.home.tile.menu.unpin = 홈에서 제거

linux.home.tile.offline = 연결되면 열림

linux.home.tile.origin.agent = 만든 에이전트: { $agent }

linux.home.tile.origin.file = 파일에서 추가됨

linux.home.tile.origin.record = 게시자: @{ $handle }

linux.home.tile.origin.record.nohandle = 공개 타일

linux.import.allhistory = 내 저널의 전체 가져오기 기록

linux.import.attention = 확인 필요

linux.import.cancel.a11y = { $name } 취소

linux.import.cannotconvert = 이 기기에서 이 사진을 변환할 수 없습니다

linux.import.checkingdetail = 전체 파일 확인 중

linux.import.checkingfile = 파일 확인 중

linux.import.delivered = 내 저널에 도착함

linux.import.discovery.a11ydismiss = { $name } 무시

linux.import.discovery.a11yimport = { $name } 가져오기

linux.import.discovery.a11yimportblogger = { $name }에서 Blogger 가져오기

linux.import.discovery.a11yimportkeep = { $name }에서 Google Keep 가져오기

linux.import.discovery.a11yimportkeepblogger = { $name }에서 Google Keep과 Blogger 가져오기

linux.import.discovery.a11yrecover = { $name } 다시 표시

linux.import.discovery.a11yreveal = 파일 앱에서 { $name } 보기

linux.import.discovery.actioncancel = 취소

linux.import.discovery.actioncheckagain = 다시 확인

linux.import.discovery.actioncheckanother = 다른 폴더 확인…

linux.import.discovery.actioncheckdefault = { $folder } 폴더 확인

linux.import.discovery.actionchecknow = 지금 확인

linux.import.discovery.actionchooseanother = 다른 폴더 선택…

linux.import.discovery.actionchoosefolder = 폴더 선택…

linux.import.discovery.actionchooselocal = 로컬 폴더 선택…

linux.import.discovery.actionclose = 결과 닫기

linux.import.discovery.actiondismiss = 무시

linux.import.discovery.actionimport = 가져오기…

linux.import.discovery.actionimportblogger = Blogger 가져오기…

linux.import.discovery.actionimportkeep = Google Keep 가져오기…

linux.import.discovery.actionimportkeepblogger = Google Keep과 Blogger 가져오기…

linux.import.discovery.actionreveal = 파일 앱에서 보기

linux.import.discovery.actionshowagain = 다시 표시

linux.import.discovery.actionswitchrepeat = 반복 확인을 { $folder } 폴더로 전환

linux.import.discovery.actiontryagain = 다시 시도

linux.import.discovery.actionturnoff = 끄기

linux.import.discovery.alldismissed = 이번 확인에서 나온 제안을 모두 무시했습니다.

linux.import.discovery.cancelled = 확인이 취소되었습니다.

linux.import.discovery.checkedheader = { $folder } 폴더 확인함 · { $when }

linux.import.discovery.checkingdetail = 파일 이름과 로컬 ZIP 파일의 파일 목록을 읽고 있습니다.

linux.import.discovery.checkingfolder = { $folder } 폴더 확인 중…

linux.import.discovery.confirmbtnentire = 전체 파일 가져오기

linux.import.discovery.confirmbtnfile = 파일 가져오기

linux.import.discovery.confirmbtnleave = 여기에 두기

linux.import.discovery.confirmbtnsendentire = 전체 파일 보내기

linux.import.discovery.confirmdestination = 보낼 곳

linux.import.discovery.confirmhealthsized = 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 항목을 추가하기 전에 미리 보고 확인할 수 있도록 내 저널이 파일을 한 시간 동안 보관하며, 실행이 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmhealthunsized = 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 항목을 추가하기 전에 미리 보고 확인할 수 있도록 내 저널이 파일을 한 시간 동안 보관하며, 실행이 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmmixedbloggersized = 이 가져오기는 Blogger만 가져오지만, 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmmixedbloggerunsized = 이 가져오기는 Blogger만 가져오지만, 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmmixedgeminisized = 이 가져오기는 Gemini 활동만 가져오지만, 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다. 단, 내 저널에서 Gemini의 원본 보관이 켜져 있으면 삭제하지 않습니다.

linux.import.discovery.confirmmixedgeminiunsized = 이 가져오기는 Gemini 활동만 가져오지만, 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다. 단, 내 저널에서 Gemini의 원본 보관이 켜져 있으면 삭제하지 않습니다.

linux.import.discovery.confirmmixedkeepbloggersized = 이 가져오기는 Google Keep과 Blogger만 가져오지만, 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmmixedkeepbloggerunsized = 이 가져오기는 Google Keep과 Blogger만 가져오지만, 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmmixedkeepsized = 이 가져오기는 Google Keep만 가져오지만, 가져오기 처리를 위해 { $size } 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmmixedkeepunsized = 이 가져오기는 Google Keep만 가져오지만, 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmregularautoremovesized = 가져오기 처리를 위해 이 { $size } 파일이 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmregularautoremoveunsized = 가져오기 처리를 위해 이 파일이 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmregularkeepablesized = 가져오기 처리를 위해 이 { $size } 파일이 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다. 단, 내 저널에서 이 형식의 원본 보관이 켜져 있으면 삭제하지 않습니다.

linux.import.discovery.confirmregularkeepableunsized = 가져오기 처리를 위해 이 파일이 내 저널로 전송됩니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다. 단, 내 저널에서 이 형식의 원본 보관이 켜져 있으면 삭제하지 않습니다.

linux.import.discovery.confirmwithphotosbloggersized = 가져오기 처리를 위해 Google Photos를 포함한 { $size } 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Blogger만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmwithphotosbloggerunsized = 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Blogger만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmwithphotoskeepbloggersized = 가져오기 처리를 위해 Google Photos를 포함한 { $size } 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep과 Blogger만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmwithphotoskeepbloggerunsized = 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep과 Blogger만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmwithphotoskeepsized = 가져오기 처리를 위해 Google Photos를 포함한 { $size } 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.confirmwithphotoskeepunsized = 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep만 가져오고 Google Photos는 가져오지 않습니다. 내 저널은 파일을 확인하고, 가져오기가 끝나면 업로드한 사본을 자동으로 삭제합니다.

linux.import.discovery.defermark = 내보내기 파일이 있는지 확인하기 전에 내 저널의 표식을 확인하세요. 그래도 파일은 직접 선택할 수 있습니다.

linux.import.discovery.deferoffline = 지금은 내 저널에 연결할 수 없어, 내 저널이 어떤 내보내기 형식을 지원하는지 이 앱이 확인할 수 없습니다. 파일을 직접 선택하거나 연결된 다음 다시 시도하세요.

linux.import.discovery.deferunpaired = 여기에서 내보내기 파일을 찾으려면 저널을 연결하세요. 지원하는 형식은 내 저널이 이 앱에 알려 줍니다. 그래도 파일은 직접 선택할 수 있습니다.

linux.import.discovery.deferunsupported = 여기에서 지원되는 내보내기 파일을 찾으려면 내 저널을 업데이트하세요. 그래도 파일은 직접 선택할 수 있습니다.

linux.import.discovery.detailsb1 = 선택한 폴더 바로 안에 있는 파일과, 그 폴더에 있는 로컬 ZIP 파일 안의 파일 목록만 살펴봅니다.

linux.import.discovery.detailsb2 = 항목의 내용을 읽거나, 압축을 풀거나, 파일 이름, 경로 또는 일치 결과를 이 컴퓨터 밖으로 보내는 일은 절대 없습니다.

linux.import.discovery.detailsb3 = 클라우드에만 있는 자리 표시자, 진행 중인 다운로드, 숨겨진 파일, 링크, 암호화되었거나 읽을 수 없는 압축 파일은 건너뜁니다.

linux.import.discovery.detailsb4 = 동기화하는 폴더와는 별개입니다. 확인을 꺼도 그 폴더에는 영향이 없습니다.

linux.import.discovery.detailstoggle = 확인할 때 살펴보는 것

linux.import.discovery.dismissedtoggle = 무시됨({ $count })

linux.import.discovery.emptyclean = { $folder } 폴더에서 지원되는 내보내기 파일을 찾지 못했습니다.

linux.import.discovery.emptypartial = { $folder } 폴더에서 지원되는 내보내기 파일을 찾지 못했지만, 확인하지 못한 항목이 일부 있습니다.

linux.import.discovery.heading = 내보내기 파일 찾기

linux.import.discovery.issueaccess = solstone 앱이 이 항목을 열지 못했습니다. 폴더 권한을 확인하거나 다른 폴더를 선택하세요.

linux.import.discovery.issuechanged = 마지막으로 확인한 뒤 이 항목이 변경되었습니다. 업데이트된 세부 정보를 검토한 다음 다시 선택하세요.

linux.import.discovery.issuefailed = 이 항목의 가져오기를 준비하지 못했습니다. 다시 확인한 다음 한 번 더 시도하세요.

linux.import.discovery.issuegone = 그 항목은 더 이상 { $folder } 폴더에 없습니다. 목록을 새로 고치려면 다시 확인하세요.

linux.import.discovery.issueunavailable = 이 가져오기에 사용할 내 저널을 확인하지 못했습니다. 저널 연결을 확인한 다음 다시 시도하세요.

linux.import.discovery.kindblogger = Blogger 내보내기 파일로 보임

linux.import.discovery.kindchat = 채팅 내보내기 파일로 보임

linux.import.discovery.kindenex = Evernote 내보내기 파일로 보임

linux.import.discovery.kindgemini = Gemini 활동 내보내기 파일로 보임

linux.import.discovery.kindhealth = Apple Health 내보내기 파일로 보임

linux.import.discovery.kindjournal = Apple 일기 내보내기 파일로 보임

linux.import.discovery.kindkeep = Google Keep 내보내기 파일로 보임

linux.import.discovery.kindkeepblogger = Google Keep과 Blogger 내보내기 파일로 보임

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 작업이 끝나면 내 저널이 업로드한 사본을 삭제하지만, Gemini의 원본 보관이 켜져 있으면 삭제하지 않습니다.

linux.import.discovery.mixedcaveatphotosdualblogger = 사진 스캔은 파일 전체를 복사하지 않고 제자리에서 이루어지며, 기억에 남는 사진만 들어옵니다. Blogger를 가져오려면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송되고, Blogger만 들어옵니다.

linux.import.discovery.mixedcaveatphotosdualkeep = 사진 스캔은 파일 전체를 복사하지 않고 제자리에서 이루어지며, 기억에 남는 사진만 들어옵니다. Google Keep을 가져오려면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송되고, Google Keep만 들어옵니다.

linux.import.discovery.mixedcaveatphotosdualkeepblogger = 사진 스캔은 파일 전체를 복사하지 않고 제자리에서 이루어지며, 기억에 남는 사진만 들어옵니다. Google Keep과 Blogger를 가져오려면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송되고, Google Keep과 Blogger만 들어옵니다.

linux.import.discovery.mixedcaveatphotosnotesblogger = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Blogger만 가져오고 Google Photos는 가져오지 않으며, 작업이 끝나면 내 저널이 업로드한 사본을 삭제합니다.

linux.import.discovery.mixedcaveatphotosnoteskeep = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep만 가져오고 Google Photos는 가져오지 않으며, 작업이 끝나면 내 저널이 업로드한 사본을 삭제합니다.

linux.import.discovery.mixedcaveatphotosnoteskeepblogger = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 Google Photos를 포함한 파일 전체가 내 저널로 전송됩니다. 이 가져오기는 Google Keep과 Blogger만 가져오고 Google Photos는 가져오지 않으며, 작업이 끝나면 내 저널이 업로드한 사본을 삭제합니다.

linux.import.discovery.mixedcaveattakeout = 혼합 ZIP · 이 항목을 선택하면 가져오기 처리를 위해 파일 전체가 내 저널로 전송됩니다. 작업이 끝나면 내 저널이 업로드한 사본을 삭제합니다.

linux.import.discovery.onetimeaccess = solstone 앱이 { $folder } 폴더를 열지 못했습니다. 폴더 권한을 확인하거나 다른 폴더를 선택하세요.

linux.import.discovery.onetimecloudbody = 이 컴퓨터의 다른 폴더로 시도하거나, 내보내기 파일을 직접 선택하세요.

linux.import.discovery.onetimecloudheadline = solstone 앱이 { $folder } 폴더를 확인할 수 없습니다

linux.import.discovery.otherheader = 한 번만 확인 · { $folder }

linux.import.discovery.othersubnote = 반복 확인은 { $repeatfolder } 폴더에서 그대로 유지됩니다.

linux.import.discovery.overlaponetime = { $folder } 폴더는 폴더 소스에서도 동기화되고 있습니다. 여기에서 내보내기 파일을 확인하는 것은 별개이며, 폴더 소스의 동기화에는 영향이 없습니다.

linux.import.discovery.overlaprepeat = { $folder } 폴더는 폴더 소스에서도 동기화되고 있습니다. 여기에서 내보내기 파일을 확인하는 것은 별개이며, 이 확인을 꺼도 폴더 소스에서는 계속 동기화됩니다.

linux.import.discovery.oversizechip = 너무 큼

linux.import.discovery.oversizedetailsized = { $size } · 이 파일은 가져오기 한도({ $limit })를 초과합니다. 서비스에서 더 작은 내보내기 파일을 제공한다면 대신 그 파일을 요청하세요.

linux.import.discovery.oversizedetailunsized = 이 파일은 가져오기 한도({ $limit })를 초과합니다. 서비스에서 더 작은 내보내기 파일을 제공한다면 대신 그 파일을 요청하세요.

linux.import.discovery.pausedaccessbody = 이전 제안은 숨겨졌습니다. 확인을 재개하려면 접근 권한을 복원하거나 다른 폴더를 선택하세요.

linux.import.discovery.pausedaccessheadline = 확인 일시 중지됨 · solstone 앱이 { $folder } 폴더에 접근할 수 없습니다

linux.import.discovery.pausedcloudbody = 이 컴퓨터의 다른 폴더로 시도하거나, { $folder } 폴더에서 내보내기 파일을 직접 선택하세요.

linux.import.discovery.pausedcloudheadline = 확인 일시 중지됨 · solstone 앱이 { $folder } 폴더를 확인할 수 없습니다

linux.import.discovery.reasonblogger = ZIP 파일 목록이 Blogger 내보내기 파일과 일치합니다.

linux.import.discovery.reasonchat = ZIP 파일 목록에 conversations.json 파일이 있습니다. ChatGPT인지 Claude인지는 내 저널이 알아냅니다.

linux.import.discovery.reasonenex = .enex 파일입니다.

linux.import.discovery.reasongemini = ZIP 파일 목록이 Gemini 활동 내보내기 파일과 일치합니다.

linux.import.discovery.reasonhealth = ZIP 파일 목록이 Apple Health 내보내기 파일과 일치합니다.

linux.import.discovery.reasonjournalfolder = 폴더 구성이 Apple 일기 내보내기 파일과 일치합니다.

linux.import.discovery.reasonjournalzip = ZIP 파일 목록이 Apple 일기 내보내기 파일과 일치합니다.

linux.import.discovery.reasonkeep = ZIP 파일 목록이 Google Keep 내보내기 파일과 일치합니다.

linux.import.discovery.reasonkeepblogger = ZIP 파일 목록이 Google Keep 및 Blogger와 일치합니다.

linux.import.discovery.reasonmixedblogger = ZIP 파일 목록이 Blogger와 일치하며 다른 파일도 들어 있습니다.

linux.import.discovery.reasonmixedgemini = ZIP 파일 목록이 Gemini 활동과 일치하며 다른 파일도 들어 있습니다.

linux.import.discovery.reasonmixedkeep = ZIP 파일 목록이 Google Keep과 일치하며 다른 파일도 들어 있습니다.

linux.import.discovery.reasonmixedkeepblogger = ZIP 파일 목록이 Google Keep 및 Blogger와 일치하며 다른 파일도 들어 있습니다.

linux.import.discovery.reasonphotosblogger = ZIP 파일 목록이 Google Photos 및 Blogger와 일치합니다.

linux.import.discovery.reasonphotoskeep = ZIP 파일 목록이 Google Photos 및 Google Keep과 일치합니다.

linux.import.discovery.reasonphotoskeepblogger = ZIP 파일 목록이 Google Photos, Google Keep 및 Blogger와 일치합니다.

linux.import.discovery.repeatactiveidle = { $folder } 폴더 자동 확인 중

linux.import.discovery.repeatmeta = 마지막 확인: { $when }

linux.import.discovery.repeatmetapartial = 마지막 확인: { $when } · 일부 항목 건너뜀

linux.import.discovery.repeatoptinempty = 요청한 내보내기 파일이 아직 도착하지 않았다면, solstone 앱이 { $folder } 폴더를 다시 확인할 수 있습니다. 앱이 시작될 때, 이 컴퓨터가 깨어날 때, 가져오기를 열 때, 그리고 앱이 실행되는 동안 약 15분마다 확인합니다. 반복 확인은 이곳에 있는 로컬 ZIP 파일 안의 파일 목록도 살펴보며, 새 내보내기 파일이 도착하면 가져오기에 개수를 표시합니다.

linux.import.discovery.repeatoptinenable = { $folder } 폴더 계속 확인

linux.import.discovery.repeatoptinheading = { $folder } 폴더를 계속 확인하시겠습니까?

linux.import.discovery.repeatoptinmatches = solstone 앱이 { $folder } 폴더를 다시 확인할 수 있습니다. 앱이 시작될 때, 이 컴퓨터가 깨어날 때, 가져오기를 열 때, 그리고 앱이 실행되는 동안 약 15분마다 확인합니다. 반복 확인은 이곳에 있는 로컬 ZIP 파일 안의 파일 목록도 살펴봅니다. 이번 확인의 결과는 그대로 유지되며, 나중에 도착하는 새 내보내기 파일만 가져오기에 개수로 표시됩니다.

linux.import.discovery.repeatoptinnotnow = 지금 안 함

linux.import.discovery.scopedefault = { $folder } 폴더에 내 저널이 가져올 수 있는 내보내기 파일이 있는지 확인하세요. 확인할 때는 그 폴더의 파일 이름과 로컬 ZIP 파일 안의 파일 목록을 읽으며, 관련 없는 ZIP 파일도 포함됩니다. 항목의 내용은 열지 않으며, 항목을 선택할 때까지 아무것도 내 저널로 전송되지 않습니다.

linux.import.discovery.scopemanual = 내 저널이 가져올 수 있는 내보내기 파일이 있는지 확인할 로컬 폴더를 선택하세요. 확인할 때는 그 폴더의 파일 이름과 로컬 ZIP 파일 안의 파일 목록을 읽으며, 관련 없는 ZIP 파일도 포함됩니다. 항목의 내용은 열지 않으며, 항목을 선택할 때까지 아무것도 내 저널로 전송되지 않습니다.

linux.import.discovery.skippedbody = solstone 앱은 아무것도 저절로 다운로드되지 않도록 클라우드 자리 표시자를 건너뜁니다. 진행 중인 다운로드, 링크, 숨겨진 항목, 암호화되었거나 읽을 수 없는 ZIP 파일, 목록 한도를 넘는 압축 파일도 건너뛰며, 매우 큰 폴더에서 확인 한도에 도달하면 나머지 항목도 건너뜁니다.

linux.import.discovery.skippedcounted = { $count ->
   *[other] { $folder } 폴더에서 확인하지 못한 항목 { $count }개를 건너뛰었습니다.
}

linux.import.discovery.skippedlimit = { $folder } 폴더의 일부 항목을 확인하지 못했습니다.

linux.import.discovery.skippedtoggle = 일부 항목을 건너뛴 이유

linux.import.discovery.splitgap = { $count ->
   *[other] 분할 파일 { $missing }번이 여기에 없으며, 전체 분할 파일 수는 알 수 없습니다. solstone 앱은 분할 파일을 자동으로 합치지 않습니다.
}

linux.import.discovery.splitguidance = 문제없이 가져오려면 원하는 제품만 포함한 더 작은 Google 테이크아웃 내보내기를 요청하세요.

linux.import.discovery.splitheading = { $count ->
   *[other] 분할된 내보내기 파일로 보임 · 분할 파일 { $count }개 찾음
}

linux.import.discovery.splitunknown = { $count ->
   *[other] 분할 파일 { $parts }번만 여기에 있으며, 전체 분할 파일 수는 알 수 없습니다. solstone 앱은 분할 파일을 자동으로 합치지 않습니다.
}

linux.import.discovery.stopped = { $folder } 폴더 확인을 중지하고, 저장된 제안과 무시한 기록을 지웠습니다. 이미 선택한 가져오기에는 영향이 없습니다.

linux.import.discovery.switchbody = { $oldfolder } 폴더 확인이 중지되고, 저장된 무시 기록이 지워집니다. 이미 선택한 가져오기에는 영향이 없습니다.

linux.import.discovery.switchconfirm = 폴더 전환

linux.import.discovery.switchheading = 반복 확인을 { $newfolder } 폴더로 전환하시겠습니까?

linux.import.discovery.switchkeep = { $oldfolder } 폴더 유지

linux.import.discovery.xdghome = 이 컴퓨터에 별도의 다운로드 폴더가 설정되어 있지 않습니다. solstone 앱은 홈 폴더 전체를 확인하지 않습니다. 대신 특정 폴더를 선택하세요.

linux.import.expired = 만료됨

linux.import.explanation = 여기에서 선택하거나 이 창에 끌어다 놓은 파일을 모두 추가합니다. 어떤 파일인지는 내 저널이 알아냅니다.

linux.import.explanationnodrop = 여기에서 선택한 파일을 모두 추가합니다. 어떤 파일인지는 내 저널이 알아냅니다.

linux.import.filecount = { $count ->
   *[other] 파일 { $count }개
}

linux.import.filekind = 내 저널은 이런 종류의 파일을 받을 수 없습니다

linux.import.filemissing = 이 기기에 있던 사본을 찾을 수 없습니다

linux.import.filenotread = 읽지 못했습니다. 다시 추가하세요

linux.import.filetoolarge = 내 저널이 받을 수 있는 크기보다 큽니다

linux.import.fileunreadable = 이 기기에 있는 사본을 더 이상 읽을 수 없습니다. 항목을 제거하고 파일을 다시 선택하세요.

linux.import.held = 지금은 내 저널에 들어가지 않고 있습니다. 각 항목에 이유가 표시됩니다.

linux.import.integritymismatch = 파일이 온전하게 도착하지 않았습니다. 다시 보내세요.

linux.import.inyourjournalrel = 내 저널에 도착함 · { $when }

linux.import.journalrefusal = 내 저널이 이 항목을 받지 못했습니다.

linux.import.moreimports = 가져오기 더 보기

linux.import.moreimportssub = 내 저널의 가이드, 옵션, 가져오기 기록

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = 이 기기에 공간이 부족합니다

linux.import.nospacejournal = 지금은 이 { $total } 파일을 저장할 공간이 부족합니다. 내 저널이 있는 곳의 공간을 확보하거나 완료되지 않은 가져오기를 취소하고 다시 시도하세요.

linux.import.nothingwassaved = 이 기기에 아무것도 저장되지 않았습니다.

linux.import.nothingyet = 아직 없습니다.

linux.import.pairagain = 내 저널이 더 이상 이 기기의 연결을 허용하지 않습니다. 가져오기 항목은 다시 페어링할 때까지 여기에서 대기합니다.

linux.import.paused = 일시 중지됨

linux.import.pauseddetail = { $total } 중 { $sent }에서 일시 중지되었습니다. 내 저널이 준비되면 여기서부터 이어집니다.

linux.import.progressof = { $total } 중 { $sent }

linux.import.progresspercent = { $total } 중 { $sent }({ $percent }%)

linux.import.progressqueued = { $count ->
   *[other] { $total } 중 { $sent } · { $count }개 더 대기 중
}

linux.import.readyinjournalcount = { $count ->
   *[other] 내 저널에 { $count }건 준비됨
}

linux.import.readytoreview = 검토할 준비가 됨

linux.import.recent.arrived.plain.a11y = { $name }, 내 저널에 도착함, { $when }.

linux.import.recent.complete = 가져오기 완료

linux.import.recent.complete.a11y = { $name }, 가져오기 완료, { $when }. 내 저널에서 열기.

linux.import.recent.complete.plain.a11y = { $name }, 가져오기 완료, { $when }.

linux.import.recent.complete.rel = 가져오기 완료 · { $when }

linux.import.recent.failed = 가져오기 실패

linux.import.recent.failed.a11y = { $name }, 가져오기 실패, { $when }. 내 저널에서 열기.

linux.import.recent.failed.plain.a11y = { $name }, 가져오기 실패, { $when }.

linux.import.recent.failed.rel = 가져오기 실패 · { $when }

linux.import.recentrow.a11y = { $name }, 내 저널에 도착함, { $when }. 내 저널에서 열기.

linux.import.remove.a11y = { $name } 제거

linux.import.removeerror = 제거하지 못했습니다. 다시 시도하세요.

linux.import.removereadytoreview = 이 기기에 있는 사본을 삭제합니다. 내 저널에 대기 중인 사본은 직접 버리거나 만료될 때까지 그대로 남습니다.

linux.import.resumingfrom = { $total } 중 { $sent }부터 재개하는 중

linux.import.reviewcount = { $count ->
   *[other] { $count }건 검토할 준비가 됨
}

linux.import.reviewdetail = 내 저널에 저장되었습니다. 시작하려면 미리 보고 확인하세요.

linux.import.reviewdetailhour = 내 저널에 저장되었습니다. 내 저널이 대기 중인 사본을 삭제하기 전에 한 시간 안에 검토하세요.

linux.import.reviewexpireddetail = 내 저널에 대기 중이던 사본이 만료되었습니다. 파일은 여전히 이 기기에 있습니다.

linux.import.reviewinjournal = 내 저널에서 검토

linux.import.reviewinjournal.a11y = 내 저널에서 { $name } 검토

linux.import.saved = 이 기기에 저장됨: { $count }

linux.import.saving = 이 기기에 저장 중: { $total } 중 { $saved }

linux.import.sendagain = 검토 목록으로 다시 보내기

linux.import.sendagain.a11y = { $name } 항목을 검토 목록으로 다시 보내기

linux.import.sending = 보내는 중

linux.import.sendingellipsis = 내 저널로 보내는 중…

linux.import.sendingtojournal = 내 저널로 보내고 있습니다.

linux.import.sizebytes = { $size } B

linux.import.sizegb = { $size } GB

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.stageddays = { $count ->
   *[other] 내 저널에서 { $display }일 치를 검토할 준비가 되었습니다.
}

linux.import.stagedfallback = 내 저널에서 검토할 준비가 되었습니다.

linux.import.stagedfile = 내 저널에서 { $file } 파일을 검토할 준비가 되었습니다.

linux.import.stagedthoughts = { $count ->
   *[other] 내 저널에서 생각 { $display }개를 검토할 준비가 되었습니다.
}

linux.import.stagedthoughtsdays = { $thoughts ->
   *[other] { $days ->
       *[other] 내 저널에서 { $daysDisplay }일에 걸친 생각 { $thoughtsDisplay }개를 검토할 준비가 되었습니다.
    }
}

linux.import.statusneedsyou = 가져오기 확인 필요

linux.import.statusneedsyousub = 이유를 보려면 가져오기를 여세요.

linux.import.statusreadytoreview = { $count ->
   *[other] 가져오기 { $display }건 검토할 준비가 됨
}

linux.import.statusreadytoreviewsub = 가져오기를 열어 검토하고 시작하세요.

linux.import.statusrow.a11y = 가져오기, { $detail }.

linux.import.steperror = 이 단계를 완료하지 못했습니다. 다시 시도하세요.

linux.import.storeerror = 이 컴퓨터에 있는 가져오기 항목을 읽지 못했습니다. 삭제된 것은 없습니다.

linux.import.tile.a11y = 가져오기, { $state }. { $detail }.

linux.import.tilediscovery = { $count ->
   *[other] 내보내기 파일로 보이는 항목 { $count }개
}

linux.import.tilediscoverya11y = { $count ->
   *[other] 가져오기, 내보내기 파일로 보이는 항목 { $count }개
}

linux.import.trynow.a11y = { $name } 지금 시도

linux.import.uploadexpired = 완료되지 않은 이 가져오기는 더 이상 내 저널에 없습니다. 다시 시도하면 처음부터 시작합니다.

linux.import.waitforjournal = 가져오기 항목은 저널을 연결할 때까지 이 기기에서 대기합니다.

linux.import.waitformark = 가져오기 항목은 내 저널의 표식을 확인할 때까지 대기합니다.

linux.import.waitforupdate = 가져오기 항목은 내 저널이 업데이트될 때까지 대기합니다.

linux.import.waiting = 대기 중

linux.import.waitingcount = { $count ->
   *[other] { $count }개 대기 중
}

linux.import.waitingdetail = 내 저널로 전송 대기 중

linux.import.waitingforjournal = 내 저널로 전송되기를 기다리고 있습니다.

linux.import.waitingforjournalshort = 내 저널을 기다리는 중

linux.import.waitingforyourreview = 검토 대기 중

linux.import.waitingreconnect = 내 저널이 다시 연결되기를 기다리고 있습니다.

linux.journalmark.journal = 저널: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = 저널: 내 저널

linux.journalmark.journalnotpaired = 저널: 페어링되지 않음

linux.journalmark.journalsmarkunavailableright = 내 저널의 표식: 지금은 사용할 수 없음

linux.journalmark.markwordsyougavedon = 입력한 표식 단어가 저널의 표식과 일치하지 않으므로 이 컴퓨터는 페어링되지 않았습니다. 단어를 확인하고, 내 저널에서 새 페어링 링크를 받아 다시 페어링하세요.

linux.journalmark.markwordsyougavedon2 = 입력한 표식 단어가 저널의 표식과 일치하지 않습니다.

linux.journalmark.notchangedcurrentpairingstays = 변경되지 않았습니다. 현재 페어링을 계속 사용합니다. 이 컴퓨터가 보관한 것 중 이 링크를 통해 그 저널로 간 것은 하나도 없습니다.

linux.journalmark.notpairedgetfreshpairing = 페어링되지 않았습니다. 내 저널에서 새 페어링 링크를 받아 이 컴퓨터를 페어링하세요.

linux.journalmark.pairingcancelledcurrentpairingstays = 페어링이 취소되었습니다. 현재 페어링을 계속 사용합니다.

linux.journalmark.pairingcancelledgetfreshpairing = 페어링이 취소되었습니다. 준비되면 내 저널에서 새 페어링 링크를 받아 다시 페어링하세요.

linux.journalmark.pastepairinglinkfromjournal = 내 저널에서 받은 페어링 링크를 붙여넣은 다음 Enter 키를 누르세요:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = 초기 설정 실패: 페어링 링크가 유효하지 않습니다.

linux.journalmark.yousaidthismarkdoesn = 이 표식이 내 저널에 표시된 표식과 일치하지 않는다고 답했으므로 이 컴퓨터는 페어링되지 않았습니다. 잘못된 링크를 붙여넣었거나 무언가 잘못되었을 수 있습니다. 내 저널에서 새 페어링 링크를 받아 다시 페어링하세요. 또는 { $literal1 } 주소로 이메일을 보내 주시면 도와드리겠습니다.

linux.metadata.autostartcomment = solstone 앱은 이 앱에 공유한 것을 받으며, 그 모두가 내 저널에 들어갑니다

linux.metadata.autostartname = solstone 앱

linux.metadata.gnomedescription = { $command }용 데스크톱 활동 보조 프로그램

linux.metadata.gnomename = solstone 활동 보조 프로그램

linux.metadata.kwindescription = { $command }용 KWin 활동 보조 프로그램

linux.metadata.kwinname = solstone 활동 보조 프로그램

linux.metadata.name = solstone

linux.metadata.packagedescription = linux용 solstone 앱입니다. 앱에 공유한 화면과 오디오를 받으며, 그 모두가 내 저널에 들어갑니다.

linux.metadata.packagesummary = linux용 solstone 앱: 공유한 것은 내 저널에 들어갑니다

linux.metadata.service = linux용 solstone 앱

linux.notification.copied = 복사됨

linux.notification.screenelementsmissing = 화면 수신을 시작할 수 없습니다. { $literal1 }에 없는 요소: { $elements }. 패키지 관리자로 { $literal1 }의 { $literal2 }, good 및 base 플러그인을 설치한 다음, 화면 페이지에서 다시 시도를 선택하세요.

linux.notification.screenelementsmissingx11 = 화면 수신을 시작할 수 없습니다. { $literal1 }에 없는 요소: { $elements }. 패키지 관리자로 { $literal1 }의 good 및 base 플러그인을 설치한 다음, 화면 페이지에서 다시 시도를 선택하세요.

linux.pair.abandon = 페어링을 처음부터 다시 시작하시겠습니까?

linux.pair.abandonbody = 처음부터 다시 시작하면 완료되지 않은 이 페어링이 여기에서 지워집니다. 내 저널에서 받은 새 링크가 필요합니다.

linux.pair.alreadypaired = 이 컴퓨터는 이미 페어링되어 있습니다. 현재 페어링은 변경되지 않았습니다.

linux.pair.cancel = 취소

linux.pair.checking = 연결 확인 중…

linux.pair.cleared = 이 컴퓨터에서 완료되지 않은 페어링을 지웠습니다. 내 저널에서 새 페어링 링크를 받으세요.

linux.pair.compare = 두 그림과 그 색상 및 각도, 그리고 두 단어를 모두 내 저널의 네트워크 화면에 있는 표식과 비교하세요.

linux.pair.connected = 내 저널에 연결됨

linux.pair.continue = 계속

linux.pair.details = 전체 표식

linux.pair.disconnect = 이 컴퓨터 연결 끊기

linux.pair.disconnectbody = 이미 내 저널에 도착한 것은 그곳에 그대로 남습니다. 이 컴퓨터에서 더 이상 아무것도 내 저널에 들어가지 않으며, 아직 대기 중인 것은 다음에 페어링하는 저널로 들어갑니다. 내 저널에서 이 컴퓨터를 제거할 때까지 내 저널의 목록에 이 컴퓨터가 계속 표시될 수 있습니다.

linux.pair.disconnectfailed = 이 컴퓨터의 연결 끊기를 마치지 못했습니다. solstone 앱을 다시 시작한 다음 페어링을 확인하세요.

linux.pair.disconnectfirst = 이 컴퓨터는 이미 페어링되어 있습니다. 새 저널을 페어링하려면 먼저 이 컴퓨터의 연결을 끊으세요. 현재 페어링은 변경되지 않았습니다.

linux.pair.disconnecttitle = 이 컴퓨터의 연결을 끊으시겠습니까?

linux.pair.ended = 이 페어링은 끝났습니다

linux.pair.endedbody = 이 기기를 내 저널에 연결하려면 새로 페어링해야 합니다.

linux.pair.incompatible = 이 컴퓨터에는 여기에서 교체할 수 없는 저장된 페어링이 이미 있습니다. 현재 페어링은 변경되지 않았습니다.

linux.pair.incomplete = 표식에는 색상, 그림, 각도가 각각 두 개씩 필요하며, 그다음에 단어 두 개가 모두 필요합니다.

linux.pair.insecurerelay = 이 링크는 HTTPS를 사용하지 않는 릴레이 주소를 사용합니다. 내 저널에서 새 페어링 링크를 받으세요.

linux.pair.intact = 현재 페어링은 변경되지 않았습니다.

linux.pair.interrupted = 표식을 확인하기 전에 페어링이 중단되었습니다. 내 저널에서 새 링크를 여세요.

linux.pair.invalid = 이 페어링 링크는 사용할 수 없습니다. 내 저널에서 새 링크를 받으세요.

linux.pair.keep = 이 페어링 시도 유지

linux.pair.keeppaired = 페어링 유지

linux.pair.link = 새 링크 사용

linux.pair.local = 이 컴퓨터에 있는 저널과 페어링하시겠습니까?

linux.pair.localcheck = 페어링하기 전에 내 저널의 네트워크 화면에서 표식을 확인하세요.

linux.pair.localfail = 이 컴퓨터에 있는 저널을 확인하지 못했습니다. 이 컴퓨터에 로그인한 것과 같은 계정으로 내 저널을 열고 다시 시도하세요.

linux.pair.localmismatch = 이 컴퓨터에 있는 저널이 페어링 링크와 일치하지 않습니다. 내 저널에서 다시 시작하세요.

linux.pair.mismatch = 표식이 일치하지 않습니다. 내 저널에서 새 페어링 링크를 받으세요.

linux.pair.nothingtoclear = 완료되지 않은 페어링이 없어 지울 것이 없습니다.

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = 한 단계 더: 내 저널의 표식을 확인하세요.{ $ws1 }{ $ws2 }내 저널의 표식: { $spoken }{ $ws1 }{ $ws1 }내 저널의 네트워크 화면에 이와 같은 표식이 표시됩니다. 정확히 일치해야 합니다.{ $ws1 }내 저널의 표식과 일치합니까? { $literal3 } 또는 { $literal4 }라고 입력하세요:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = 한 단계 더: 내 저널의 표식을 확인하세요.{ $ws1 }{ $ws2 }내 저널의 표식: 지금은 사용할 수 없음{ $ws1 }{ $ws1 }확인하지 못했습니다.{ $ws1 }이 컴퓨터가 내 저널의 표식을 알아내지 못해 비교할 것이 없습니다. 링크가 내 저널에서 온 것이 확실할 때만 { $literal3 }를 입력하세요.{ $ws1 }그래도 페어링하려면 { $literal3 }, 중지하려면 { $literal4 }이라고 입력하세요:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = 페어링이 취소되었습니다. 이 컴퓨터가 보관한 것 중 이 링크를 통해 그 저널로 간 것은 하나도 없습니다. 준비되면 내 저널에서 새 페어링 링크를 받아 초기 설정을 다시 실행하세요.

linux.pair.pending = 진행 상황은 이 기기에 있습니다. 페어링을 마치려면 다시 시도하세요.

linux.pair.restart = 페어링 처음부터 다시 시작

linux.pair.retained = 페어링은 여전히 이 기기에 있습니다. 내 저널이 실행 중인지 확인하고 다시 시도하세요.

linux.pair.stopapp = 이 명령을 실행하기 전에 solstone 앱을 중지하고, 실행한 뒤에 앱을 다시 시작하세요.

linux.pair.storage = 이 컴퓨터에서 페어링 세부 정보를 읽거나 저장하지 못했습니다.

linux.pair.terminal = 내 저널의 네트워크 화면에 있는 전체 표식을 입력하세요. 단어와 숫자만 순서대로, 사이에 공백을 두고 입력해도 됩니다.

linux.pair.themarkwordsyougavedontmatchthejournalsma = 입력한 표식 단어가 저널의 표식과 일치하지 않으므로 이 컴퓨터는 페어링되지 않았습니다. 이 컴퓨터가 보관한 것 중 이 링크를 통해 그 저널로 간 것은 하나도 없습니다. 단어를 확인하고, 내 저널에서 새 페어링 링크를 받아 초기 설정을 다시 실행하세요.

linux.pair.thiscomputercouldntworkoutthejournalsmarks = 이 컴퓨터가 저널의 표식을 알아내지 못해, 입력한 단어와 대조할 수 없습니다. 이 컴퓨터는 페어링되지 않았습니다. 이 컴퓨터가 보관한 것 중 이 링크를 통해 그 저널로 간 것은 하나도 없습니다. 직접 결정하려면 내 저널에서 새 페어링 링크를 받아 터미널에서 초기 설정을 실행하세요.

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = 이 컴퓨터가 저널의 표식을 알아내지 못해, 입력한 단어와 대조할 수 없습니다. 내 저널의 표식을 직접 확인하기를 기다리는 중입니다. 확인하기 전까지는 대기 중인 것이 하나도 내 저널에 들어가지 않습니다. 직접 결정하려면 터미널에서 { $literal1 } 명령을 실행하세요.

linux.pair.unfinished = 페어링이 확인되지 않았습니다

linux.pair.unknown = 연결을 확인하지 못했습니다

linux.pair.unreadable = 내 저널의 표식을 표시하지 못했습니다. 페어링하기 전에 다시 시도하세요.

linux.pair.whenyourereadyrunsolstonelinuxconfirm = 준비되면 다음을 실행하세요: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = 이 표식이 내 저널에 표시된 표식과 일치하지 않는다고 답했으므로 이 컴퓨터는 페어링되지 않았습니다. 이 컴퓨터가 보관한 것 중 이 링크를 통해 그 저널로 간 것은 하나도 없습니다. 잘못된 링크를 붙여넣었거나 무언가 잘못되었을 수 있습니다. 내 저널에서 새 페어링 링크를 받아 초기 설정을 다시 실행하세요. 또는 { $literal1 } 주소로 이메일을 보내 주시면 도와드리겠습니다.

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = 데스크톱에 연결하지 못해, 필요한 것이 무엇인지 확인하지 못했습니다

linux.panel.couldnotreachthesolstoneappx = solstone 앱에 연결하지 못했습니다: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = 이 데스크톱에 연결하지 못해, 필요한 것이 무엇인지 알아내지 못했습니다.

linux.panel.donethepaneliconisinyourpanelnow = 완료되었습니다. 이제 패널에 패널 아이콘이 있습니다.

linux.panel.dontaskagain = 다시 묻지 않기

linux.panel.erroractivityhelperassetsdirectorynotfound = 오류: 활동 보조 프로그램 파일이 있는 디렉터리를 찾지 못했습니다

linux.panel.errorfailedtocopygnomeactivityhelperx = 오류: { $literal1 } 활동 보조 프로그램을 복사하지 못했습니다: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = 오류: { $literal1 } 활동 보조 프로그램을 복사하지 못했습니다: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = 오류: { $source }에서 활동 보조 프로그램 파일을 찾지 못했습니다

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 }에서 알 수 없는 답을 보냈습니다: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 }에서 확장 프로그램을 설치했지만 켜지 못했습니다

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 }에서 확장 프로그램을 불러오지 않도록 설정되어 있어, 이 방법으로는 패널 아이콘을 다시 표시할 수 없습니다

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = 패널 아이콘을 표시하려면 { $literal1 }에 확장 프로그램 하나가 필요합니다. 일시 중지와 재개는 그 아이콘에 있습니다.

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 }에 확장 프로그램이 추가되었지만 패널 아이콘이 표시되지 않았습니다. 어디까지 진행되었는지 보려면 { $literal2 } doctor 명령을 실행하세요.

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 }에 확장 프로그램이 추가되었지만 패널 아이콘이 아직 표시되지 않았습니다. 잠시 기다린 다음 실행하세요: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 }에서 확인을 요청합니다. 패널 아이콘 확장 프로그램을 추가하려면 수락하세요.

linux.panel.gnomewouldnotturntheextensionon = { $literal1 }에서 확장 프로그램을 켜지 않았습니다

linux.panel.installedactivityhelperassetstouserdatadirect = 활동 보조 프로그램 파일을 사용자 데이터 디렉터리에 설치했습니다.

linux.panel.logoutandbackinthenrunthisagain = 데스크톱에서 로그아웃했다가 다시 로그인한 다음, 이 명령을 다시 실행하세요.

linux.panel.nochangeyoucanrunthisagainanytime = 변경된 것이 없습니다. 언제든 다시 실행할 수 있습니다.

linux.panel.noinstalledappindicatorextensiontoturnon = 설치된 앱 표시기 확장 프로그램이 없어 켤 것이 없습니다

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = 참고: 데스크톱 세션에서 확장 프로그램이나 스크립트를 직접 켜야 합니다.

linux.panel.nothingherecansetupapanelicononthisdesktop = 여기에는 이 데스크톱에 패널 아이콘을 설정할 방법이 없습니다.

linux.panel.nothingtodo = 할 일이 없습니다.

linux.panel.nothingtosetuphere = 여기에서 설정할 것이 없습니다.

linux.panel.notnow = 지금 안 함

linux.panel.notrunning = solstone 앱이 실행 중이 아니므로 일시 중지하거나 재개할 것이 없습니다.

linux.panel.pausedforminutes = { $count ->
   *[other] { $count }분 동안 일시 중지됩니다. 더 일찍 끝내려면 { $literal1 } resume 명령을 실행하세요.
}

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = 일시 중지되었습니다. 다시 켜려면 { $literal1 } resume 명령을 실행하세요.

linux.panel.setitup = 설정

linux.panel.solstoneapp = solstone 앱

linux.panel.thedownloadedextensioncouldnotbeunpacked = 다운로드한 확장 프로그램의 압축을 풀지 못했습니다

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = 확장 프로그램을 다운로드하지 못했습니다. 네트워크 연결을 확인하세요

linux.panel.thegnomeextensionisalreadyonifthepanelicon = { $literal1 } 확장 프로그램이 이미 켜져 있습니다. 그래도 패널 아이콘이 없으면 데스크톱에서 로그아웃했다가 다시 로그인하세요.

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = { $literal1 } 확장 프로그램이 설치되어 있지만 꺼져 있습니다. 지금 켜는 중입니다.

linux.panel.thepaneliconextensionisinstalledbutgnomehas = 패널 아이콘 확장 프로그램이 설치되었지만 { $literal1 }에서 아직 인식하지 못했습니다.

linux.panel.thepaneliconextensionisinstalledlogoutandba = 패널 아이콘 확장 프로그램이 설치되었습니다. 데스크톱에서 로그아웃했다가 다시 로그인한 다음 { $literal1 } 명령을 다시 실행하세요.

linux.panel.thepaneliconisalreadyavailableonthisdesktop = 이 데스크톱에서는 이미 패널 아이콘을 사용할 수 있습니다.

linux.panel.thepaneliconisnotsetupx = 패널 아이콘이 설정되지 않았습니다: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = 패널 아이콘이 준비되었습니다. 이제 패널에서 일시 중지하고 재개할 수 있습니다.

linux.panel.thesolstoneappisnotrunningsothereisnothing = solstone 앱이 실행 중이 아니므로 일시 중지하거나 재개할 것이 없습니다.

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = 이 데스크톱에서는 확장 프로그램 설치가 허용되지 않습니다

linux.panelicon.resumed = 재개되었습니다.

linux.pill.refusedwaitingcount = { $count ->
   *[other] 다시 페어링 · { $count }개 대기 중
}

linux.pill.syncingcount = { $count ->
   *[other] { $count }개 동기화 중
}

linux.pill.syncinglinger = 동기화 중

linux.pill.waitingcount = { $count ->
   *[other] { $count }개 대기 중
}

linux.pill.waitingunconfirmed = 동기화 대기 중

linux.screenshots.bringcount = { $count ->
   *[other] 스크린샷 { $formatted }장 가져오기
}

linux.screenshots.missinggeneric = 스크린샷 폴더가 더 이상 이 컴퓨터에 없습니다.

linux.screenshots.refusedcount = { $count ->
   *[other] 스크린샷 { $formatted }장은 들어올 수 없어 폴더에 그대로 있습니다.
}

linux.screenshots.total = { $count ->
   *[other] 스크린샷 { $formatted }장
}

linux.screenshots.unreadable = { $folder } 폴더를 읽을 수 없습니다.

linux.screenshots.unreadablecount = { $count ->
   *[other] 스크린샷 { $formatted }장을 읽지 못했습니다.
}

linux.screenshots.unreadablegeneric = 스크린샷 폴더를 읽을 수 없습니다.

linux.service.currentexecutablehasnoparentdirectory = 현재 실행 파일에 상위 디렉터리가 없습니다

linux.service.errorremovingxx = { $value1 } 파일을 제거하지 못했습니다: { $error }

linux.service.errorwritingservicefilesx = 서비스 파일을 쓰지 못했습니다: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = HOME 변수가 설정되지 않아 사용자 서비스 파일의 위치를 찾을 수 없습니다

linux.service.invalidservicepid = 잘못된 서비스 PID

linux.service.keepsrunningafterlogout = 로그아웃한 뒤에도 solstone 앱은 계속 실행되며, 이 컴퓨터가 시작될 때 함께 시작됩니다. 이를 위해 앱이 이 컴퓨터 계정의 lingering 설정을 켰으므로, 다른 백그라운드 서비스도 계속 실행됩니다. lingering 설정을 끄려면: { $literal1 }

linux.service.loginstartunchanged = 로그인 시 시작 설정을 변경하지 못했습니다.

linux.service.loginstartunchangeddetail = 로그인 시 시작 설정을 변경하지 못했습니다: { $error }. { $literal1 } 명령으로 확인하거나 { $literal2 } 사이트를 방문하세요.

linux.service.removed = { $value1 } 파일을 제거했습니다

linux.service.servicepidunavailable = 서비스 PID를 사용할 수 없음

linux.service.servicerestartfailedx = 서비스를 다시 시작하지 못했습니다: { $error }

linux.service.stopsafterlogout = 이 컴퓨터에서 로그아웃하면 solstone 앱이 중지되며, 컴퓨터를 다시 시작한 뒤에는 로그인할 때까지 꺼져 있습니다. 계속 실행하려면: { $literal1 }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = systemctl 명령으로 { $literal1 }.service를 다시 시작하지 못했습니다:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = systemctl 명령을 찾을 수 없음

linux.service.systemctlstopfailed = systemctl stop 명령 실패

linux.service.warningcouldnotremoveerror = 경고: { $value1 } 파일을 제거하지 못했습니다: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = 경고: 브라우저 등록을 모두 제거하지는 못했습니다: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = 경고: 브라우저 등록을 모두 쓰지는 못했습니다: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = 경고: systemctl enable --now 명령이 실패했습니다. 오류를 확인하려면 '{ $literal1 }' 명령을 실행하세요

linux.service.warningsystemctlenablenowfailedxrunsystemctl = 경고: systemctl enable --now 명령이 실패했습니다: { $error }. systemd를 사용할 수 있게 되면 '{ $literal1 }' 명령을 실행하세요

linux.service.warningsystemctlstartfailedrunsystemctluserst = 경고: systemctl start 명령이 실패했습니다. 오류를 확인하려면 '{ $literal1 }' 명령을 실행하세요

linux.service.warningsystemctlstartfailedxrunsystemctluser = 경고: systemctl start 명령이 실패했습니다: { $error }. systemd를 사용할 수 있게 되면 '{ $literal1 }' 명령을 실행하세요

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = 경고: systemctl { $operation } 명령이 실패했습니다. 오류를 확인하려면 '{ $literal1 } { $operation }' 명령을 실행하세요

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = 경고: systemctl { $operation } 명령이 실패했습니다: { $error }. systemd를 사용할 수 있게 되면 '{ $literal1 } { $operation }' 명령을 실행하세요

linux.service.wrotex = { $value1 } 파일을 썼습니다

linux.shared.cli.versionlastknown = { $value1 }(마지막으로 확인됨)

linux.shared.copy.connected = 연결됨

linux.shared.copy.status = 상태

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = 내 저널의 네트워크 화면에 이와 똑같은 표식이 표시됩니다. 정확히 일치해야 합니다.

linux.shared.health.unknown = 알 수 없음

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = 여기에서는 confirm 명령이 내 저널의 표식을 물어볼 수 없습니다. 터미널에서 실행하거나, --mark "word word" 옵션으로 표식의 두 단어를 전달하세요.

linux.shared.pair.couldntverify = 확인하지 못했습니다.

linux.shared.pair.doesthismatchyourjournaltypeyesorno = 내 저널의 표식과 일치합니까? { $literal1 } 또는 { $literal2 }라고 입력하세요:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = { $literal1 } 같은 형식으로 내 저널 표식의 두 단어를 입력하세요.

linux.shared.pair.notpaired = 페어링되지 않았습니다.

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = 여기에서는 setup 명령이 내 저널의 표식을 물어볼 수 없습니다. 터미널에서 실행하거나, --mark "word word" 옵션으로 표식의 두 단어를 전달하세요.

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = 내 저널의 네트워크 화면에 표시되는 표식의 두 단어. 물어볼 수 있는 터미널이 없을 때 필요합니다.

linux.shared.pair.typecontinuetopairanywayorcanceltostop = 그래도 페어링하려면 { $literal1 }, 중지하려면 { $literal2 }이라고 입력하세요:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = 내 저널의 표식을 직접 확인하기를 기다리는 중입니다. 확인하기 전까지는 대기 중인 것이 하나도 내 저널에 들어가지 않습니다.

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = 내 저널의 표식은 이미 확인되었습니다. 할 일이 없습니다.

linux.shared.tray.offline = 오프라인

linux.sharedsources.also = 이 소스가 있는 다른 기기

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = 다른 기기 { $count }대에서

linux.sharedsources.one = 다른 기기에서

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = 활동은 여전히 켜져 있습니다.

linux.shell.afternoon = 안녕하세요

linux.shell.amountsince = { $date }부터 { $total }

linux.shell.attention = 확인 필요

linux.shell.browserroomfull = 지금은 브라우저 페이지를 더 받을 공간이 없습니다.

linux.shell.browserunavailable = 지금은 브라우저 페이지를 시작할 수 없습니다.

linux.shell.checking = 확인 중…

linux.shell.evening = 안녕하세요

linux.shell.hourcount = { $count ->
   *[other] { $display }시간
}

linux.shell.hoursago = { $count ->
   *[other] { $display }시간 전
}

linux.shell.intakeunreadable = 지금까지 받은 양의 기록을 읽지 못했습니다.

linux.shell.itemcount = { $count ->
   *[other] 항목 { $display }개
}

linux.shell.lessthanminute = 1분 미만

linux.shell.lessthanminuteleft = 일시 중지됨, 1분 미만 남음

linux.shell.minutecount = { $count ->
   *[other] { $display }분
}

linux.shell.minutesago = { $minutes }분 전

linux.shell.month.april = 4월

linux.shell.month.august = 8월

linux.shell.month.december = 12월

linux.shell.month.february = 2월

linux.shell.month.january = 1월

linux.shell.month.july = 7월

linux.shell.month.june = 6월

linux.shell.month.march = 3월

linux.shell.month.may = 5월

linux.shell.month.november = 11월

linux.shell.month.october = 10월

linux.shell.month.september = 9월

linux.shell.monthday = { $month } { $day }일

linux.shell.monthdayyear = { $year }년 { $month } { $day }일

linux.shell.morning = 좋은 아침입니다

linux.shell.notecount = { $count ->
   *[other] 메모 { $display }개
}

linux.shell.pagecount = { $count ->
   *[other] { $display }페이지
}

linux.shell.pauseminutesleft = { $count ->
   *[other] 일시 중지됨, { $count }분 남음
}

linux.shell.readytosetup = 설정할 준비가 됨

linux.shell.screenactivityfailed = 데스크톱 활동을 저장하지 못했습니다.

linux.shell.screenmissingplugin = 필요한 { $literal1 } 플러그인이 없습니다.

linux.shell.screensharingnotallowed = 화면 공유가 허용되지 않았습니다.

linux.shell.screenshotcount = { $count ->
   *[other] 스크린샷 { $display }장
}

linux.shell.screenstartfailed = 화면 수신을 시작하지 못했습니다.

linux.shell.settingup = 설정 중

linux.shell.terminalrestarting = 터미널 수신을 계속 실행하지 못했습니다.

linux.shell.terminaltmuxmissing = { $literal1 }를 찾지 못했습니다.

linux.shell.terminalunavailable = 지금은 터미널 세션을 시작할 수 없습니다.

linux.shell.terminalwaitinglegacy = solstone for { $literal1 }가 여전히 설치되어 있습니다.

linux.shell.tileneedsattention = { $source } 확인 필요

linux.shell.untilresume = 재개할 때까지 일시 중지됨

linux.shell.withactivity = 활동 포함

linux.shell.withaudio = 오디오 포함

linux.shell.withaudioactivity = 오디오 및 활동 포함

linux.shell.yesterday = 어제

linux.state.stoppedbyanerrorrestarting = 오류로 중지됨, 다시 시작하는 중

linux.state.terminalisoff = 터미널이 꺼져 있습니다

linux.state.terminalrunning = 실행 중

linux.state.tmuxnotfound = { $literal1 }를 찾을 수 없음

linux.state.waitingsolstonefortmuxisstillinstalled = 대기 중: solstone for { $literal1 }가 여전히 설치되어 있습니다. 이 앱으로 옮기려면 앱에서 터미널을 켜거나 `{ $literal2 } terminal on` 명령을 실행하세요

linux.status.browsernobrowserconnected = 브라우저: 연결된 브라우저 없음

linux.status.browserthesolstoneappisnotrunning = 브라우저: solstone 앱이 실행 중이 아닙니다

linux.status.heldoldestdays = { $count ->
   *[other] 가장 오래된 것 { $count }일 전
}

linux.status.heldsegments = { $count ->
   *[other] 보관 중: 전송되지 않은 구간 { $count }개
}

linux.status.heldsummary = { $held }, { $oldest }

linux.status.pausedsononewpagesaretaken = { $ws1 }일시 중지되어 새 페이지를 받지 않습니다

linux.status.theroomforbrowserpagesonthis = { $ws1 }이 컴퓨터의 브라우저 페이지 보관 공간이 가득 차서, 일부가 내 저널에 들어갈 때까지 새 페이지를 받지 않습니다

linux.sync.checkingjournal = 저널 확인 중...

linux.sync.checkingx = { $day } 확인 중...

linux.sync.probefailednextinxs = { $count ->
   *[other] 연결 점검 실패, { $count }초 후 다음 점검
}

linux.sync.probingjournal = 저널 연결 점검 중...

linux.sync.syncing = 동기화 중...

linux.sync.uploadingx = { $segment-key } 업로드 중

linux.sync.xsuntilprobe = { $count ->
   *[other] 연결 점검까지 { $count }초
}

linux.synchealth.ifyourecentlyresetjournal = 최근에 내 저널을 초기화했다면 이 기기를 다시 페어링하세요.

linux.synchealth.thisislesscertainthan = 직접 연결보다 확실성이 낮습니다.

linux.technical.heldnote = 이 컴퓨터에 보관 중인 항목은 전달하거나 완료하지 못한 것입니다. 거부된 항목은 앱이 스스로 다시 시도합니다. 보관하고 싶지 않은 항목만 여기에서 삭제하세요.

linux.technical.removeconfirm = 보관 중인 이 항목을 이 컴퓨터에서 삭제하시겠습니까? 이 작업은 되돌릴 수 없습니다.

linux.technical.removefailed = 지금은 이 항목을 삭제하지 못했습니다. 잠시 후에 다시 시도하세요.

linux.technical.removing = 삭제 중…

linux.terminal.control.bringold = 대기 중인 것을 옮기는 중

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation } solstone 앱이 실행 중이 아닙니다. 앱이 시작되면 적용됩니다.

linux.terminal.control.couldnotmovesolstonetmux = solstone for { $literal1 }를 이 앱으로 옮기지 못했습니다: { $error }

linux.terminal.control.couldnotreachsolstoneapp = solstone 앱에 연결하지 못했습니다: { $error }

linux.terminal.control.couldnotrecordmoveyet = 옮긴 기록을 아직 남기지 못했습니다: { $error }

linux.terminal.control.couldnotsavethaterror = 저장하지 못했습니다: { $error }

linux.terminal.control.couldntusefolder = { $ws1 }{ $folder } 폴더를 사용하지 못했습니다: 폴더 안에 읽을 수 없는 것이 있습니다

linux.terminal.control.couldntusefoldererror = { $ws1 }{ $folder } 폴더를 사용하지 못했습니다: { $error }(세부 정보: { $record }, 도움말: { $literal1 })

linux.terminal.control.finishing = 마무리하는 중

linux.terminal.control.ignoredsettingkey = { $ws1 }무시된 설정: { $key }

linux.terminal.control.isoff = 터미널이 꺼져 있습니다.

linux.terminal.control.ison = 터미널이 켜져 있습니다.

linux.terminal.control.morethanoneoldpairing = { $ws1 }이전 페어링이 둘 이상 있음: { $value1 }

linux.terminal.control.moving = solstone for tmux를 이 앱으로 옮기는 중입니다.

linux.terminal.control.movingsolstonetmuxneedsok = solstone for { $literal1 }를 이 앱으로 옮기려면 승인이 필요합니다. 터미널에서 이 명령을 실행하거나, `terminal adopt-{ $literal1 }` 명령에 --yes 옵션을 추가하세요.

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }solstone for { $literal2 }를 이 앱으로 옮기는 중: { $phase }

linux.terminal.control.newterminalhistory = { $ws1 }여기서부터 새 터미널 기록이 시작되며, 이미 내 저널에 있는 것은 그대로 남습니다

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }여기서부터 새 터미널 기록이 시작되며, 이미 내 저널에 있는 것은 그대로 남습니다({ $reason })

linux.terminal.control.nosolstonetmuxmove = 이 앱으로 옮길 solstone for { $literal1 }가 없습니다.

linux.terminal.control.oldsegmentsheldcount = { $count ->
   *[other] { $ws1 }이전 구간 { $count }개 보류됨
}

linux.terminal.control.problem = { $ws1 }문제: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = solstone for { $literal1 }를 옮긴 기록을 읽을 수 없습니다: { $value1 }. 지원팀에 문의하고, 그 기록은 삭제하지 마세요.

linux.terminal.control.screenaudiorestartappafter = 화면 및 오디오: 이 컴퓨터의 데스크톱에 로그인한 뒤 앱을 다시 시작하세요

linux.terminal.control.screenisoff = 화면, 오디오, 데스크톱 활동이 꺼져 있습니다.

linux.terminal.control.screenison = 화면, 오디오, 데스크톱 활동이 켜져 있습니다.

linux.terminal.control.screenoffstatus = 화면, 오디오, 데스크톱 활동: 꺼짐

linux.terminal.control.segmentsheldcount = { $count ->
   *[other] { $ws1 }구간 { $count }개 보관 중
}

linux.terminal.control.segmentsunfinishedcount = { $count ->
   *[other] { $ws1 }터미널이 다시 실행되기를 기다리는 미완료 구간 { $count }개
}

linux.terminal.control.segmentswaitingcount = { $count ->
   *[other] { $ws1 }구간 { $count }개 업로드 대기 중
}

linux.terminal.control.solstoneappdidnotanswer = solstone 앱이 제시간에 응답하지 않았습니다. 잠시 후에 다시 시도하세요

linux.terminal.control.solstoneappdidnotanswer2 = solstone 앱이 응답하지 않아 변경된 것이 없습니다. 잠시 후에 다시 시도하세요.

linux.terminal.control.solstoneappisstartingtry = solstone 앱이 시작되는 중입니다. 잠시 후에 다시 시도하세요.

linux.terminal.control.solstoneappisstillmoving = solstone 앱이 solstone for { $literal1 }를 아직 옮기고 있습니다. 이 작업은 저절로 끝납니다.

linux.terminal.control.solstoneappneedsrestartingbefore = solstone for { $literal1 }를 이 앱으로 옮기려면 먼저 solstone 앱을 다시 시작해야 합니다.

linux.terminal.control.solstonetmuxhasalreadymoved = solstone for { $literal1 }를 이미 이 앱으로 옮겼습니다.

linux.terminal.control.solstonetmuxhasmoved = solstone for { $literal1 }를 이 앱으로 옮겼습니다.

linux.terminal.control.solstonetmuxhasmovedsolstone = solstone for { $literal1 }를 이 앱으로 옮겼습니다. 나머지는 solstone 앱이 시작되면 마무리합니다.

linux.terminal.control.solstonetmuxisstillinstalled = solstone for { $literal1 }가 여전히 이 컴퓨터에 설치되어 있어 지금은 터미널이 꺼져 있습니다

linux.terminal.control.stopold = 기존 앱을 중지하는 중

linux.terminal.control.thismovessolstonetmuxinto = solstone for { $literal1 }를 이 앱으로 옮기며, 기존 앱은 완전히 중지됩니다. 기존 앱에서 아직 대기 중인 것은 이 앱을 통해 내 저널에 들어가고, 들어갈 수 없는 것은 이 컴퓨터에 남습니다. 이 앱이 아직 페어링되지 않았으면 solstone for { $literal1 }가 사용하는 저널과 페어링됩니다. 지금 옮기시겠습니까? [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.tmuxsegmentscount = { $count ->
   *[other] { $ws1 }solstone for { $literal2 }의 구간 { $count }개 업로드 대기 중
}

linux.terminal.control.waitinganswer = { $ws1 }대기 중: { $answer }

linux.terminal.malformedcommand = 형식이 잘못된 명령

linux.terminal.reason.differentjournal = 기존 앱이 다른 저널을 사용함

linux.terminal.reason.forbidden = 저널이 허용하지 않음

linux.terminal.reason.httpstatus = 저널에서 오류를 반환함

linux.terminal.reason.httpstatuscode = 저널에서 { $code } 오류를 반환함

linux.terminal.reason.journaltooold = 저널 버전이 너무 오래됨

linux.terminal.reason.journalunreachable = 저널에 연결할 수 없음

linux.terminal.reason.nooldpairing = 이전 페어링 없음

linux.terminal.reason.operationconflict = 요청 두 건이 충돌함

linux.terminal.reason.other = 다시 시도할 예정

linux.terminal.reason.paireddevicenotfound = 이전 페어링을 찾지 못함

linux.terminal.reason.protocolunsupported = 저널 업데이트 필요

linux.terminal.reason.replayforbidden = 이미 사용된 요청임

linux.terminal.reason.requestinvalid = 요청이 수락되지 않음

linux.terminal.reason.selfreplacement = 기존 앱의 페어링이 이 앱과 같음

linux.terminal.reason.targetconflict = 이전 페어링이 이미 교체됨

linux.terminal.reason.twooldpairings = 이전 페어링이 둘 이상 있음

linux.terminal.reason.unknowncode = 알 수 없는 이유({ $code })

linux.terminal.state.stoppedbyerrorrestartingerror = 오류로 중지됨, 다시 시작하는 중: { $error }

linux.terminal.state.stoppedbyitself = 엔진이 저절로 중지됨

linux.terminal.takeover.couldnotremoveerror = { $value1 } 파일을 제거하지 못했습니다: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 } 파일은 solstone for { $literal1 } 서비스가 아니므로 아무것도 변경하지 않았습니다.

linux.terminal.takeover.stillrunning = solstone for { $literal1 }가 여전히 실행 중입니다.

linux.terminal.takeover.stillstopping = solstone for { $literal1 }가 아직 중지되는 중입니다.

linux.terminal.takeover.wouldnotstop = solstone for { $literal1 }가 중지되지 않았습니다.

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = 터미널 설정을 저장하지 못했습니다: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = 터미널을 켜지 못했습니다: { $error }

linux.terminal.warning = 경고: { $detail }

linux.tile.manage = 타일 페이지에서 관리

linux.tile.moreoptions = 추가 옵션

linux.tile.notice.busy = 내 저널에서 열린 타일이 너무 많습니다. 사용하지 않는 타일을 닫거나 나중에 다시 시도하세요.

linux.tile.notice.cantopenhere = 이 컴퓨터에서는 타일을 열 수 없습니다.

linux.tile.notice.closed = 이 타일이 닫혔습니다. 홈에 아직 있으면 홈에서 다시 여세요.

linux.tile.notice.offline = 지금은 내 저널에 연결할 수 없습니다. 이 타일을 열려면 다시 연결하세요.

linux.tile.reload = 새로 고침

linux.tile.reloadtile = 타일 새로 고침

linux.tile.unpin = 홈에서 제거

linux.ui.terminalterminalstatus = 터미널: { $terminal-status }

linux.welcome.alert = 내 저널의 알림을 받으려면 저널을 연결하세요.

linux.welcome.another = 다른 컴퓨터 사용

linux.welcome.back = ‹ 뒤로

linux.welcome.begin = 기억 시작하기

linux.welcome.confirm = 확인하면 대기 중인 기억이 이 저널로 들어갑니다.

linux.welcome.connect = 내 저널 연결

linux.welcome.connectsubmit = 연결

linux.welcome.create = 내 저널 만들기

linux.welcome.demodevices = 기기

linux.welcome.demonetwork = 네트워크

linux.welcome.demopair = 기기 페어링

linux.welcome.existing = 이미 저널이 있습니다

linux.welcome.find = 내 저널이 실행되는 컴퓨터나 이미 내 저널과 페어링된 기기에서 내 저널의 대시보드를 여세요. 휴대전화에서는 "더 보기"부터 시작하세요. 네트워크 화면에서 기기까지 스크롤한 다음 기기 페어링을 선택하세요.

linux.welcome.here = 이 기기에 있음

linux.welcome.intro = 지금 시작할 수 있습니다. 내 저널을 연결할 때까지 기억은 이 기기에서 대기합니다.

linux.welcome.legendbook = 내 저널에 있음

linux.welcome.legenddevice = 이 기기에 있음

linux.welcome.legendplay = 애니메이션 다시 재생

linux.welcome.linux = linux

linux.welcome.local = 내 저널을 연결할 때까지 기억은 이 기기에서 대기합니다.

linux.welcome.mac = mac

linux.welcome.range = 얼마나 이전까지 가져올지 한 번만 선택하면 되도록 먼저 내 저널을 연결하세요.

linux.welcome.save = 이 기기에 선택한 내용을 저장하지 못했습니다. 다시 시도하세요.

linux.welcome.saveretrying = 이 기기에 선택한 내용을 아직 저장하지 못했습니다. 선택한 내용은 solstone 앱이 실행되는 동안 계속 적용되며, solstone 앱이 저장을 계속 시도합니다.

linux.welcome.service = 페어링 링크를 사용하려면 홈에서 solstone 앱을 시작하세요.

linux.welcome.some = 일부 기억이 이 기기에서 대기 중입니다.

linux.welcome.startingdetail = 페어링 링크를 붙여넣을 수 있도록 solstone 앱을 시작하는 중입니다.

linux.local.home = 기억이 머물 곳을 마련하세요

linux.local.homeinvite = 언제든 소스를 켜세요. 들어오는 것은 내 저널을 연결할 때까지 이 기기에서 대기합니다.

linux.local.homewaiting = { $count ->
    *[other] 기억 { $formatted }개가 내 저널을 기다리고 있습니다
}

linux.local.homewaitingline = 내 저널이 연결되면 대기 중인 것이 들어갑니다.

linux.local.homefilling = 기억이 내 저널에 들어가고 있습니다

linux.local.homeconnected = 내 저널이 연결되었습니다

linux.local.homeleft = { $count ->
    *[other] 들어갈 기억 { $formatted }개 남음
}

linux.welcome.title = solstone에 오신 것을 환영합니다.

linux.welcome.unknown = 이 기기는 아직 전체 개수를 표시할 수 없습니다.

linux.welcome.waiting = { $count ->
   *[other] 기억 { $formatted }개 대기 중
}

linux.welcome.where = 어디인지 보기

linux.welcome.windows = windows

linux.window.addmore = 더 추가

linux.window.allcaughtup = 밀린 항목 없음

linux.window.audioactivityonly = 화면에서 "활동만"을 끄고 설정을 저장한 다음 앱을 다시 시작하세요.

linux.window.audiobreath = solstone 앱은 화면 소스가 꺼져 있어도 소리를 받아 내 저널에 넣습니다.

linux.window.audioinputs = 마이크와 컴퓨터 소리

linux.window.audiounavailable = 소리 설정을 확인한 다음 오디오를 껐다가 다시 켜세요.

linux.window.available = 사용 가능

linux.window.brightharbor = bright · harbor

linux.window.browserdiscard = 대기 중인 브라우저 페이지 버리기

linux.window.browserdiscardcommit = 페이지 버리기

linux.window.browserdiscardconfirm = 아직 내 저널로 전송 대기 중인 브라우저 페이지가 이 컴퓨터에서 삭제됩니다.

linux.window.browserdiscarded = 버림

linux.window.browserdiscardfailed = 버리기를 완료하지 못했습니다. 남은 것은 여전히 이 컴퓨터에 있습니다.

linux.window.browserroomfull = 이 컴퓨터의 브라우저 페이지 보관 공간이 가득 찼습니다. 대기 중인 페이지가 내 저널에 들어가거나 그 페이지를 버릴 때까지 새 페이지가 들어오지 않습니다.

linux.window.browsers = 브라우저

linux.window.browsersbreath = 허용한 사이트에서 solstone 확장 프로그램은 페이지의 텍스트와 대략적인 레이아웃을 받으며, 그 모두가 내 저널에 들어갑니다.

linux.window.browsersgap = 페이지는 solstone 확장 프로그램에서 들어옵니다. 여기에는 이를 켜거나 끄는 스위치가 없습니다.

linux.window.cancel = 취소

linux.window.checkingyourjournal = 내 저널을 확인하고 있습니다.

linux.window.choosefiles = 파일 선택…

linux.window.choosenewdownloadname = 기존 파일을 그대로 두려면 새 이름을 선택하세요

linux.window.close = 닫기

linux.window.connectajournal = 저널 연결

linux.window.connected = 연결됨

linux.window.connection = 연결

linux.window.everythinginyourjournal = 모든 것이 내 저널에 있습니다

linux.window.exitfullscreen = 전체 화면 나가기

linux.window.files = 파일

linux.window.foregroundtitleurlidle = { $route }; 포그라운드: { $foreground }; 제목: { $title }; URL: { $url }; 유휴: { $idle }

linux.window.goesalongwithit = 함께 받는 항목

linux.window.help = 도움말

linux.window.home = ‹ 홈

linux.window.home.vcb176487 = 홈

linux.window.import = 가져오기

linux.window.keptonthiscomputer = 이 컴퓨터에 보관 중

linux.window.kilobytes = { $size } KB

linux.window.keptpartial = { $size } (일부)

linux.window.lastreached = 마지막으로 연결한 시각

linux.window.lasttakenin = 마지막으로 받은 시각

linux.window.leftout = 제외됨

linux.window.megabytes = { $size } MB

linux.window.nothingyet = 아직 아무것도 없음

linux.window.notpaired = 페어링되지 않음

linux.window.obsidian = { $literal1 }

linux.window.offsub = 언제든 켤 수 있습니다.

linux.window.ok = 확인

linux.window.onthisdevice = 이 기기에 있음

linux.window.pause = 일시 중지 ▾

linux.window.recent = 최근 항목

linux.window.remove = 제거

linux.window.remove.vf022f0fa = { $value1 } 항목을 제거하시겠습니까?

linux.window.resume = 재개

linux.window.screen = 화면

linux.window.screenactivityfailed = 이 컴퓨터에 데스크톱 활동을 저장하지 못했습니다. 남은 공간을 확인한 다음 다시 시도를 선택하세요.

linux.window.screenaudioandactivitystillon = 오디오와 활동은 여전히 켜져 있습니다.

linux.window.screenaudiostillon = 오디오는 여전히 켜져 있습니다.

linux.window.screenbreath = solstone 앱은 화면에 있는 것을 받아 내 저널에 넣습니다. 아래에서 끄지 않으면 데스크톱 활동도 화면과 함께 시작됩니다.

linux.window.screenloginunavailable = 어느 세션이 맨 앞에 있는지 확인할 수 없습니다.

linux.window.screenloginunavailabledetail = 어느 세션이 맨 앞에 있는지 확인할 수 없습니다. { $literal1 } 서비스가 실행 중인지 확인한 다음 다시 시도를 선택하세요.

linux.window.screenmissingelements = 화면 수신을 시작할 수 없습니다. { $literal1 }에 없는 요소: { $elements }. 패키지 관리자로 { $literal1 }의 { $literal2 }, good 및 base 플러그인을 설치한 다음 다시 시도를 선택하세요.

linux.window.screenmissingelementsx11 = 화면 수신을 시작할 수 없습니다. { $literal1 }에 없는 요소: { $elements }. 패키지 관리자로 { $literal1 }의 good 및 base 플러그인을 설치한 다음 다시 시도를 선택하세요.

linux.window.screenretrying = 첫 시도에서 화면 수신이 시작되지 않았습니다. 잠시 후에 다시 시도합니다.

linux.window.screensharingnotallowed = 화면 공유가 허용되지 않았습니다. 화면을 공유하려면 다시 시도를 선택하고, 데스크톱 활동을 중지하려면 화면 소스를 끄세요.

linux.window.screensound = 소리에는 마이크와 이 컴퓨터에서 재생되는 소리가 포함됩니다. 하나를 사용할 수 없어도 다른 하나는 계속 들어옵니다.

linux.window.screenstartfailed = 화면 수신을 시작하지 못했습니다.

linux.window.screenunreachable = 데스크톱에 연결할 수 없습니다.

linux.window.screenunreachabledetail = 데스크톱 세션에 연결할 수 없습니다. 다시 시도를 선택하거나, 데스크톱에서 로그아웃했다가 다시 로그인하세요.

linux.window.screenwaiting = 화면 수신을 기다리는 중입니다.

linux.window.sidebar = 사이드바

linux.window.sofar = 지금까지

linux.window.somethingyouwereaddingdidntfinish = 추가하던 항목이 끝까지 저장되지 않았습니다. 다시 추가하세요.

linux.window.sources = 소스

linux.window.startatlogin = 로그인 시 시작

linux.window.startsatlogin = 이 컴퓨터에 로그인하면 solstone 앱이 시작됩니다.

linux.window.status = 상태

linux.window.status.vaff1290e = ‹ 상태

linux.window.takeoutphotos.action.addmissingparts = 빠진 분할 파일 추가…

linux.window.takeoutphotos.action.addmoreparts = 분할 파일 더 추가…

linux.window.takeoutphotos.action.cancel = 취소

linux.window.takeoutphotos.action.cancelimport = 가져오기 취소

linux.window.takeoutphotos.action.cancelscan = 스캔 취소

linux.window.takeoutphotos.action.chooseanotherfolder = 다른 폴더 선택…

linux.window.takeoutphotos.action.choosearchives = 분할 압축 파일 선택…

linux.window.takeoutphotos.action.chooseexporttoresume = 재개할 내보내기 파일 선택…

linux.window.takeoutphotos.action.choosefolder = 압축을 푼 폴더 선택…

linux.window.takeoutphotos.action.close = 닫기

linux.window.takeoutphotos.action.dismiss = 닫기

linux.window.takeoutphotos.action.done = 완료

linux.window.takeoutphotos.action.locateexport = 내보내기 파일 찾기…

linux.window.takeoutphotos.action.openreview = 내 저널에서 검토

linux.window.takeoutphotos.action.openupdates = 업데이트 열기

linux.window.takeoutphotos.action.remove = 제거

linux.window.takeoutphotos.action.removea11y = 선택 항목에서 { $name } 제거

linux.window.takeoutphotos.action.rescantoresume = 다시 스캔하여 재개

linux.window.takeoutphotos.action.scanagain = 다시 스캔

linux.window.takeoutphotos.action.scanexport = 내보내기 파일 스캔

linux.window.takeoutphotos.action.startfreshscan = 새 스캔 시작

linux.window.takeoutphotos.action.stophere = 여기서 중지

linux.window.takeoutphotos.action.tryagain = 다시 시도

linux.window.takeoutphotos.action.viewinjournal = 내 저널에서 보기

linux.window.takeoutphotos.availability.featuredisabled = 이 빌드에서는 Google 테이크아웃 사진 스캔이 아직 준비되지 않았습니다. 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

linux.window.takeoutphotos.availability.markunconfirmed = Google 테이크아웃 내보내기 파일을 스캔하기 전에 내 저널의 표식을 확인하세요. 확인할 때까지 아무것도 내 저널로 전송되지 않습니다.

linux.window.takeoutphotos.availability.offline = 지금은 내 저널에 연결할 수 없습니다. 기억에 남는 사진 중 무엇을 가져올지 선택하려면 solstone 앱에 내 저널이 필요합니다. 연결된 다음 다시 시도하세요.

linux.window.takeoutphotos.availability.serviceunavailable = 지금은 Google 테이크아웃 사진 스캔을 사용할 수 없습니다. 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

linux.window.takeoutphotos.availability.unpaired = Google 테이크아웃 사진을 가져오려면 저널을 연결하세요. 기억에 남는 사진 중 무엇을 가져올지는 내 저널이 선택합니다.

linux.window.takeoutphotos.cancelconfirm.heading = 사진 가져오기를 중지하시겠습니까?

linux.window.takeoutphotos.cancelconfirm.keepgoing = 계속 진행

linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
   *[other] 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여 연결된 상태로 유지됩니다.
}

linux.window.takeoutphotos.cancelconfirm.received = { $count ->
   *[other] 사진 { $display }장은 이미 내 저널에 도착했으며 그대로 유지됩니다. 내 저널에서 이 가져오기를 검토하거나 사진을 개별적으로 삭제할 수 있습니다.
}

linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
   *[other] 남은 사진 { $display }장은 가져오지 않습니다.
}

linux.window.takeoutphotos.cancelconfirm.stop = 사진 가져오기 중지

linux.window.takeoutphotos.cancelconfirm.untouched = 내보내기 파일은 그대로 유지됩니다.

linux.window.takeoutphotos.cancelled.bodynone = 내 저널에 아무것도 추가되지 않았습니다. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.cancelled.heading = 가져오기 취소됨

linux.window.takeoutphotos.cancelled.nomore = 사진이 더 들어오지 않습니다. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.cancelled.received = { $count ->
   *[other] 이미 도착한 사진 { $display }장은 내 저널에 남습니다.
}

linux.window.takeoutphotos.cancelled.stoppedheading = 가져오기 중지됨

linux.window.takeoutphotos.completed.availability = { $count ->
   *[other] 내 저널이 보관하는 사진은 내 저널이 설명을 마치면 해당 날짜에 표시됩니다.
}

linux.window.takeoutphotos.completed.localdups = { $count ->
   *[other] 이 내보내기 파일 안의 중복 사본 { $display }개를 로컬에서 하나로 합쳤습니다.
}

linux.window.takeoutphotos.completed.maincopyplain = 내보내기 파일은 기본 사본으로 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.completed.maincopyreceived = 내보내기 파일은 기본 사본으로 원래 위치에 그대로 있습니다. 내 저널에서 이 가져오기를 검토하거나 사진을 개별적으로 삭제할 수 있습니다.

linux.window.takeoutphotos.completed.matched.allbody = { $count ->
   *[other] 선택된 사진 { $display }장 모두 이미 내 저널에 있는 사진과 일치하여, 사본을 더 추가하지 않고 연결했습니다.
}

linux.window.takeoutphotos.completed.matched.heading = Google 테이크아웃 사진이 일치했습니다

linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
   *[other] 선택된 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여, 사본을 더 추가하지 않고 연결했습니다.
}

linux.window.takeoutphotos.completed.otherleftout = { $count ->
   *[other] 선택된 다른 사진 { $display }장은 이전에 내 저널에서 제외되어 이번에도 들어오지 않았습니다.
}

linux.window.takeoutphotos.completed.othermatched = { $count ->
   *[other] 선택된 다른 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여, 사본을 더 추가하지 않고 연결했습니다.
}

linux.window.takeoutphotos.completed.othersuppressed = { $count ->
   *[other] 선택된 다른 사진 { $display }장은 이전에 내 저널에서 제거되어 이번에도 들어오지 않았습니다.
}

linux.window.takeoutphotos.completed.received.heading = Google 테이크아웃 사진을 받았습니다

linux.window.takeoutphotos.completed.received.plain = { $count ->
   *[other] 사진 { $display }장이 내 저널에 도착했습니다.
}

linux.window.takeoutphotos.completed.received.single = { $count ->
   *[other] 사진 { $display }장이 내 저널에 도착했습니다({ $date }).
}

linux.window.takeoutphotos.completed.received.span = 사진 { $display }장이 내 저널에 도착했습니다({ $earliest }~{ $latest }).

linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
   *[other] 선택된 사진 { $display }장 모두 이전에 내 저널에서 제외되어 이번에도 들어오지 않았습니다.
}

linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
   *[other] 선택된 사진 { $display }장 모두 이전에 내 저널에서 제거되어 이번에도 들어오지 않았습니다.
}

linux.window.takeoutphotos.completed.stayedout.heading = 추가된 새 사진 없음

linux.window.takeoutphotos.destination = 보낼 곳

linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
   *[other] 이전에 내 저널에서 제외된 사진 { $display }장(들어오지 않음)
}

linux.window.takeoutphotos.details.linked = { $count ->
   *[other] 이미 내 저널에 있는 사진과 일치한 사진 { $display }장(연결됨)
}

linux.window.takeoutphotos.details.localdups = { $count ->
   *[other] 내보내기 파일에서 하나로 합친 중복 사본 { $display }개
}

linux.window.takeoutphotos.details.otherleftout = { $count ->
   *[other] 제외된 다른 항목 { $display }개
}

linux.window.takeoutphotos.details.summary = 가져오기 세부 정보

linux.window.takeoutphotos.details.suppressed = { $count ->
   *[other] 이전에 내 저널에서 제거된 사진 { $display }장(들어오지 않음)
}

linux.window.takeoutphotos.details.unreadable = { $count ->
   *[other] 읽을 수 없는 항목 { $display }개 건너뜀
}

linux.window.takeoutphotos.details.unsupported = { $count ->
   *[other] 지원되지 않는 형식의 사진 { $display }장 건너뜀
}

linux.window.takeoutphotos.discovery.a11y.scanphotos = { $name }의 사진 검토 및 스캔

linux.window.takeoutphotos.discovery.action.scanphotos = 사진 스캔…

linux.window.takeoutphotos.discovery.guarantee = 제자리에서 스캔합니다. 압축 파일 전체는 복사되지 않고 기억에 남는 사진만 들어오며, 내보내기 파일은 계속 기본 사본으로 남습니다.

linux.window.takeoutphotos.discovery.kindphotos = Google Photos 내보내기 파일로 보임

linux.window.takeoutphotos.discovery.kindphotosmixedexport = Google Photos 내보내기 파일로 보임 · 혼합 내보내기 파일

linux.window.takeoutphotos.discovery.kindphotosmixedzip = Google Photos 내보내기 파일로 보임 · 혼합 ZIP

linux.window.takeoutphotos.discovery.mixedcaveat = 이 내보내기 파일에 있는 다른 Google 테이크아웃 제품은 여기에서 가져오지 않습니다. 지원되는 다른 Google 테이크아웃 제품을 가져오려면 Google Photos를 뺀 별도의 내보내기를 요청하세요.

linux.window.takeoutphotos.discovery.reasonphotos = ZIP 파일 목록이 Google Photos와 일치합니다.

linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
   *[other] 분할 파일 { $display }개의 ZIP 파일 목록이 Google Photos와 일치합니다.
}

linux.window.takeoutphotos.empty.noeligible.body = solstone 앱이 이 내보내기 파일에서 확인 조건에 맞는 JPEG 또는 PNG 사진을 찾지 못했습니다. 내보내기 파일은 그대로 유지됩니다.

linux.window.takeoutphotos.empty.noeligible.heading = 확인 조건에 맞는 사진 없음

linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
   *[other] 확인한 사진 { $display }장 중에 기억에 남는 사진이 없었습니다. 내보내기 파일은 그대로 유지됩니다.
}

linux.window.takeoutphotos.empty.nomemorable.heading = 가져올 기억에 남는 사진 없음

linux.window.takeoutphotos.empty.nophotos.body = solstone 앱이 이 내보내기 파일에서 확인할 사진 파일을 찾지 못했습니다. 내보내기 파일은 그대로 유지됩니다.

linux.window.takeoutphotos.empty.nophotos.heading = 확인할 사진을 찾을 수 없음

linux.window.takeoutphotos.failed.archive.body = 분할 압축 파일이 하나 이상 손상되었거나 불완전해 보입니다. 해당 분할 파일을 다시 다운로드하거나 Google 테이크아웃에서 새 내보내기를 요청한 다음 다시 시도하세요. 복사된 것은 없습니다.

linux.window.takeoutphotos.failed.archive.bodypartial = 분할 압축 파일이 하나 이상 손상되었거나 불완전해 보입니다. 해당 분할 파일을 다시 다운로드하거나 Google 테이크아웃에서 새 내보내기를 요청한 다음, 다시 스캔하여 남은 사진을 가져오세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.failed.archive.heading = 이 압축 파일을 읽지 못했습니다

linux.window.takeoutphotos.failed.encrypted.body = solstone 앱은 비밀번호로 보호된 압축 파일을 스캔할 수 없습니다. 먼저 압축을 푼 다음 대신 그 폴더를 선택하세요. 복사된 것은 없습니다.

linux.window.takeoutphotos.failed.encrypted.heading = 암호화된 압축 파일을 읽지 못했습니다

linux.window.takeoutphotos.failed.folder.body = solstone 앱이 이 폴더를 끝까지 읽지 못했습니다. 바로 가기, 별칭, 클라우드에만 있는 자리 표시자 없이 읽을 수 있는 로컬 파일만 들어 있는지 확인한 다음 다시 시도하세요. 복사된 것은 없습니다.

linux.window.takeoutphotos.failed.folder.bodypartial = solstone 앱이 이 폴더를 끝까지 읽지 못했습니다. 바로 가기, 별칭, 클라우드에만 있는 자리 표시자 없이 읽을 수 있는 로컬 파일만 들어 있는지 확인한 다음, 다시 스캔하여 남은 사진을 가져오세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.failed.folder.heading = 이 내보내기 폴더를 읽지 못했습니다

linux.window.takeoutphotos.failed.generic.body = 가져오기가 끝나기 전에 문제가 발생했습니다. 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

linux.window.takeoutphotos.failed.generic.bodypartial = 가져오기가 끝나기 전에 문제가 발생했습니다. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.failed.generic.heading = Google 테이크아웃 사진 가져오기를 완료하지 못했습니다

linux.window.takeoutphotos.failed.limit.body = 이 내보내기는 파일이나 데이터가 너무 많아 제자리에서 한 번에 가져올 수 없습니다. 번호가 붙은 분할 파일을 빼지 말고, Google 테이크아웃에서 범위를 좁힌 온전한 내보내기를 요청하세요. 복사된 것은 없습니다.

linux.window.takeoutphotos.failed.limit.bodypartial = 이 내보내기는 제자리에서 한 번에 가져올 수 있는 한도를 초과했습니다. 번호가 붙은 분할 파일을 빼지 말고, Google 테이크아웃에서 범위를 좁힌 온전한 내보내기를 요청하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.failed.limit.heading = 내보내기 파일이 너무 커서 한 번에 가져올 수 없습니다

linux.window.takeoutphotos.failed.limittgz.body = 이 TGZ 내보내기 파일은 TGZ 가져오기 한도를 초과했습니다. 먼저 압축을 풀고 그 폴더를 선택하거나, Google 테이크아웃에서 ZIP 또는 범위를 좁힌 온전한 내보내기를 요청하세요. 복사된 것은 없습니다.

linux.window.takeoutphotos.failed.limittgz.bodypartial = 이 TGZ 내보내기 파일은 TGZ 가져오기 한도를 초과했습니다. 남은 사진을 가져오려면 먼저 압축을 풀고 그 폴더를 선택하거나, Google 테이크아웃에서 ZIP 또는 범위를 좁힌 온전한 내보내기를 요청하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.failed.limittgz.heading = 내보내기 파일이 너무 커서 TGZ로 가져올 수 없습니다

linux.window.takeoutphotos.failed.space.body = 내 저널이 있는 곳의 공간을 확보한 다음 다시 시작하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.failed.space.bodypartial = 내 저널이 있는 곳의 공간을 확보한 다음, 변경하지 않은 내보내기 파일을 다시 스캔하여 나머지를 가져오세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.failed.space.heading = 내 저널을 위한 공간이 부족합니다

linux.window.takeoutphotos.heading = Google 테이크아웃 사진

linux.window.takeoutphotos.how.b1 = solstone 앱은 ZIP 또는 TGZ 분할 파일이나 압축을 푼 내보내기 폴더에서 사진의 날짜, 위치, 즐겨찾기 여부, 그리고 스크린샷인지, 공유된 것인지, 휴지통에 있는지를 로컬에서 읽습니다.

linux.window.takeoutphotos.how.b2 = 내 저널은 그 세부 정보만으로 기억에 남는 사진 중 어떤 사진이 내 하루하루에 어울리는지 선택합니다. 파일 경로, 파일 이름, 앨범 이름, 인물 목록은 이 컴퓨터에 남아 있습니다.

linux.window.takeoutphotos.how.b3 = 확인하기 전에는 어떤 사진 이미지도 내 저널에 들어가지 않으며, 확인한 뒤에도 선택된 사진의 작은 사본만 들어옵니다.

linux.window.takeoutphotos.how.b4 = 공유된 사진은 즐겨찾기로 표시한 것이 아니면 제외됩니다.

linux.window.takeoutphotos.how.b5 = 이 버전은 JPEG 및 PNG 사진을 읽습니다. 동영상은 건너뛰며, HEIC 같은 다른 사진 형식은 건너뛰고 개수를 셉니다.

linux.window.takeoutphotos.how.b6 = TGZ 압축 파일은 확인한 뒤 선택된 사진을 위해 로컬에서 한 번 더 읽어야 합니다.

linux.window.takeoutphotos.how.b7 = 클라우드에만 있는 자리 표시자는 다운로드하지 않으며, 이 기능이 Google에 로그인하거나 저절로 내보내기 파일을 계속 확인하는 일은 절대 없습니다.

linux.window.takeoutphotos.how.trigger = 스캔 방식

linux.window.takeoutphotos.interrupted.changedheading = 일시 중지됨 · 내보내기 파일 변경됨

linux.window.takeoutphotos.interrupted.changedscanbody = 스캔하는 동안 내보내기 파일이 변경되었으므로 새 스캔을 시작하세요. 내 저널에 들어간 것은 없습니다.

linux.window.takeoutphotos.interrupted.changedtransferbody = 스캔한 뒤 내보내기 파일이 변경되었으므로, 남은 사진을 가져오려면 새 스캔을 시작하세요.

linux.window.takeoutphotos.interrupted.errorbodyinplace = 이 가져오기가 끝나기 전에 중단되었습니다. 남은 사진을 가져오려면 변경하지 않은 내보내기 파일을 다시 스캔하고 다시 확인하세요.

linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } 남은 사진을 가져오려면 변경하지 않은 내보내기 파일을 다시 스캔하고 다시 확인하세요.

linux.window.takeoutphotos.interrupted.errorbodyrechoose = 이 가져오기가 끝나기 전에 중단되었습니다. 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.

linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.

linux.window.takeoutphotos.interrupted.missingbody = 드라이브를 다시 연결하거나 변경하지 않은 내보내기 파일을 찾아, 다시 스캔하고 나머지 가져오기를 마치세요.

linux.window.takeoutphotos.interrupted.missingheading = 재개하지 못함 · 내보내기 파일을 찾을 수 없음

linux.window.takeoutphotos.interrupted.offlineautobody = 이 실행이 만료되기 전에 내 저널이 다시 연결되면 자동으로 재개됩니다. 그렇지 않으면 변경하지 않은 내보내기 파일을 다시 스캔하여 마칠 수 있습니다.

linux.window.takeoutphotos.interrupted.offlineautoheading = 일시 중지됨 · 내 저널을 기다리는 중

linux.window.takeoutphotos.interrupted.offlinemanualheading = 일시 중지됨 · 내 저널에 연결할 수 없음

linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = 내 저널에 연결할 수 없었습니다. 다시 연결되면 변경하지 않은 내보내기 파일을 다시 스캔하고 다시 확인하여 남은 사진을 가져오세요.

linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = 내 저널에 연결할 수 없었습니다. 다시 연결되면 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.

linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
   *[other] 가져올 사진이 { $display }장 남았습니다. 변경하지 않은 내보내기 파일을 다시 스캔하고 다시 확인하여 마저 가져오세요.
}

linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
   *[other] 가져올 사진이 { $display }장 남았습니다. 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.
}

linux.window.takeoutphotos.interrupted.restartbodyunknown = 이전 가져오기가 완료되지 않았습니다. 변경하지 않은 내보내기 파일을 다시 선택하여 다시 스캔하고, 남은 사진 가져오기를 확인하세요.

linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
   *[other] 선택된 사진 { $totalDisplay }장 중 { $doneDisplay }장에서 가져오기 일시 중지됨
}

linux.window.takeoutphotos.interrupted.restartheadingplain = 가져오기 일시 중지됨

linux.window.takeoutphotos.interrupted.scanbody = 내 저널에 들어간 것은 없습니다. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.interrupted.scanheading = 스캔을 완료하지 못했습니다

linux.window.takeoutphotos.issue.cloud.body = solstone 앱은 다운로드가 시작되지 않도록 클라우드에만 있는 자리 표시자를 열지 않습니다. 먼저 전체 내보내기 파일을 로컬에 다운로드한 다음 다시 선택하세요.

linux.window.takeoutphotos.issue.cloud.heading = { $count ->
   *[other] 파일 { $display }개가 이 컴퓨터에 다운로드되어 있지 않습니다
}

linux.window.takeoutphotos.issue.gap.bodyplural = Google 테이크아웃은 사진과 그 날짜 파일을 서로 다른 분할 파일에 넣을 수 있습니다. 모든 분할 파일에서 사진과 날짜 파일이 짝이 맞도록, 스캔하기 전에 분할 파일 { $missing }번을 추가하세요.

linux.window.takeoutphotos.issue.gap.bodysingular = Google 테이크아웃은 사진과 그 날짜 파일을 서로 다른 분할 파일에 넣을 수 있습니다. 모든 분할 파일에서 사진과 날짜 파일이 짝이 맞도록, 스캔하기 전에 분할 파일 { $missing }번을 추가하세요.

linux.window.takeoutphotos.issue.gap.headingplural = 분할 파일 { $missing }번이 없습니다

linux.window.takeoutphotos.issue.gap.headingsingular = 분할 파일 { $missing }번이 없습니다

linux.window.takeoutphotos.issue.location.body = 바로 가기, 별칭 또는 네트워크 폴더가 아닌, 로컬 드라이브에 있는 파일이나 폴더를 선택하세요. 복사된 것은 없습니다.

linux.window.takeoutphotos.issue.location.heading = 지원되지 않는 내보내기 파일 위치

linux.window.takeoutphotos.issue.mixed.body = 하나의 Google 테이크아웃 내보내기에서 나온, 번호가 서로 다른 ZIP 또는 TGZ 분할 파일을 선택하세요.

linux.window.takeoutphotos.issue.mixed.heading = 이 분할 파일들은 함께 스캔할 수 없습니다

linux.window.takeoutphotos.issue.notphotos.body = solstone 앱이 선택한 항목에서 Google Photos 내보내기 파일을 찾지 못했습니다. 파일은 그대로 유지됩니다.

linux.window.takeoutphotos.issue.notphotos.bodysuggested = Google Photos가 아니라 { $kind } 파일로 보입니다. 대신 "파일 선택…"으로 선택하세요.

linux.window.takeoutphotos.issue.notphotos.heading = 여기에서 Google Photos를 찾을 수 없습니다

linux.window.takeoutphotos.issue.pickerlimit.body = 분할 압축 파일은 한 번에 128개까지 선택할 수 있으므로, 앞서 선택한 분할 파일을 포함해 이 선택이 지워졌습니다. "분할 파일 더 추가…"를 사용해 모든 분할 파일을 한 번에 128개까지 나누어 다시 선택한 다음, 스캔을 한 번만 시작하세요. 이 한도 때문에 새 내보내기가 필요한 것은 아니며, 이전 가져오기와 일시 중지된 가져오기는 그대로 유지됩니다.

linux.window.takeoutphotos.issue.pickerlimit.heading = 한 번에 선택한 분할 압축 파일이 너무 많습니다

linux.window.takeoutphotos.issue.unreadable.body = solstone 앱이 이 로컬 내보내기 파일을 열지 못했습니다. 로컬 드라이브에 있는 읽을 수 있는 파일인지 확인한 다음 다시 시도하세요. 복사된 것은 없습니다.

linux.window.takeoutphotos.issue.unreadable.heading = 선택한 항목을 읽지 못했습니다

linux.window.takeoutphotos.picker.helper = 한 내보내기의 ZIP 또는 TGZ 분할 파일을 모두 선택하거나, 압축을 푼 Google 테이크아웃 폴더를 선택하세요.

linux.window.takeoutphotos.preparing.archives = { $count ->
   *[other] 분할 압축 파일 { $display }개 선택됨({ $size })
}

linux.window.takeoutphotos.preparing.folder = 압축을 푼 내보내기 폴더: { $folder }

linux.window.takeoutphotos.preparing.tgznote = TGZ 분할 파일은 처음부터 끝까지 차례로 읽습니다. 그래서 스캔할 때와 선택된 사진을 가져올 때 각각 한 번씩 로컬에서 압축 파일을 읽습니다.

linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
   *[other] 분할 파일 { $parts }번을 선택했습니다. Google 테이크아웃은 내보내기에 분할 파일이 몇 개인지 알려 주지 않으므로, 남은 분할 파일이 있으면 스캔하기 전에 추가하세요.
}

linux.window.takeoutphotos.prescan.disclosure = 내보내기 파일은 원래 위치에 그대로 있으며 계속 기본 사본으로 남습니다. solstone 앱은 압축 파일 전체를 절대 복사하지 않으며, 기억에 남는 사진만 작은 사본으로 들어옵니다. 큰 내보내기 파일은 로컬에서 읽는 데 시간이 걸릴 수 있습니다.

linux.window.takeoutphotos.recap.leftout = { $count ->
   *[other] 선택된 사진 { $display }장은 이전에 내 저널에서 제외되어 이번에도 들어오지 않았습니다.
}

linux.window.takeoutphotos.recap.matched = { $count ->
   *[other] 선택된 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여 연결된 상태로 유지됩니다.
}

linux.window.takeoutphotos.recap.none = 아직 도착한 새 사진이 없습니다.

linux.window.takeoutphotos.recap.received = { $count ->
   *[other] 사진 { $display }장은 이미 내 저널에 도착했으며 그대로 유지됩니다.
}

linux.window.takeoutphotos.recap.suppressed = { $count ->
   *[other] 선택된 사진 { $display }장은 이전에 내 저널에서 제거되어 이번에도 들어오지 않았습니다.
}

linux.window.takeoutphotos.review.body = 스캔이 끝났습니다. 항목이 들어오기 전에 내 저널에서 선택된 사진, 날짜 범위, 세부 정보를 검토하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.review.bodyresuming = 변경하지 않은 내보내기 파일의 재스캔이 끝났습니다. 남은 사진을 가져오려면 내 저널에서 확인하세요. 내보내기 파일은 원래 위치에 그대로 있습니다.

linux.window.takeoutphotos.review.heading = 내 저널에서 검토할 준비가 됨

linux.window.takeoutphotos.review.headingresuming = 내 저널에서 확인할 준비가 됨

linux.window.takeoutphotos.scan.localdetail = 로컬에서 사진 세부 정보를 읽고 날짜를 맞추고 있습니다. 아직 가져온 사진은 없습니다.

linux.window.takeoutphotos.scan.localheading = 내보내기 파일을 제자리에서 스캔하는 중…

linux.window.takeoutphotos.scan.partcounter = 분할 파일 { $total }개 중 { $done }번째

linux.window.takeoutphotos.scan.photoschecked = { $count ->
   *[other] 사진 { $display }장 확인함
}

linux.window.takeoutphotos.scan.photosfound = { $count ->
   *[other] 사진 { $display }장 찾음
}

linux.window.takeoutphotos.scan.selectingdetail = 내 저널이 그 세부 정보로 어떤 사진이 내 하루하루에 어울리는지 선택하고 있습니다. 아직 가져온 사진은 없습니다.

linux.window.takeoutphotos.scan.selectingheading = 내 저널과 함께 기억에 남는 사진을 선택하는 중…

linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
   *[other] 읽을 수 없는 항목 { $display }개 건너뜀
}

linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
   *[other] 지원되지 않는 형식의 사진 { $display }장 건너뜀
}

linux.window.takeoutphotos.tile.attention = Google 테이크아웃 사진 · 이유를 보려면 가져오기 열기

linux.window.takeoutphotos.tile.paused = Google 테이크아웃 사진

linux.window.takeoutphotos.tile.review = Google 테이크아웃 사진 검토

linux.window.takeoutphotos.tile.scanning = Google 테이크아웃 사진

linux.window.takeoutphotos.tile.scanningword = 스캔 중

linux.window.takeoutphotos.tile.sending = { $count ->
   *[other] Google 테이크아웃 사진 { $totalDisplay }장 중 { $doneDisplay }장
}

linux.window.takeoutphotos.transfer.arrived = { $count ->
   *[other] 사진 { $display }장이 내 저널에 도착했습니다.
}

linux.window.takeoutphotos.transfer.availability = 내 저널이 보관하는 사진은 내 저널이 설명을 마치면 해당 날짜에 표시됩니다.

linux.window.takeoutphotos.transfer.heading = 선택된 사진 가져오는 중…

linux.window.takeoutphotos.transfer.linked = { $count ->
   *[other] 사진 { $display }장은 이미 내 저널에 있는 사진과 일치하여, 사본을 더 추가하지 않고 연결했습니다.
}

linux.window.takeoutphotos.transfer.progressarrived = { $count ->
   *[other] 사진 { $totalDisplay }장 중 { $doneDisplay }장이 내 저널에 도착함
}

linux.window.takeoutphotos.transfer.progressfinished = { $count ->
   *[other] 선택된 사진 { $totalDisplay }장 중 { $doneDisplay }장 완료
}

linux.window.takeoutphotos.transfer.tgznote = TGZ 압축 파일에서 선택된 사진을 로컬로 읽고 있습니다.

linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
   *[other] 스캔하는 동안 읽을 수 없는 항목 { $display }개를 건너뛰었습니다.
}

linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
   *[other] 스캔하는 동안 지원되지 않는 형식의 사진 { $display }장을 건너뛰었습니다.
}

linux.window.takeoutphotos.unsupported.body = 제자리 Google 테이크아웃 스캔에서 사진을 선택하려면 내 저널을 업데이트해야 합니다. 내보내기 파일은 원래 위치에 그대로 있으며 복사되지 않습니다.

linux.window.takeoutphotos.unsupported.heading = Google 테이크아웃 사진을 가져오려면 내 저널을 업데이트하세요

linux.window.technicaldetails = 기술 세부 정보

linux.window.terminal = 터미널


linux.window.terminalbreath = solstone 앱은 이 컴퓨터에 있는 내 { $literal1 } 세션만 받으며, { $literal2 } 연결로 사용하는 세션도 포함됩니다. 앱이 그 세션에서 받는 모든 것은 내 저널에 들어갑니다.


linux.window.terminalrestarting = 터미널 수신을 계속 실행하지 못했습니다. 다시 시도를 선택하세요.

linux.window.terminaltmuxmissing = 이 컴퓨터에서 { $literal1 }를 찾지 못했습니다. { $literal1 }를 설치한 다음 다시 시도를 선택하세요.

linux.window.terminalwaitinglegacy = solstone for { $literal1 }가 여전히 설치되어 있습니다. 이 앱으로 옮기려면 터미널에서 { $literal2 } terminal on 명령을 실행하세요.

linux.window.thecopyisalreadygonesothis = 사본은 이미 없으므로 여기에서만 지워집니다.

linux.window.thiscomputer = 이 컴퓨터

linux.window.thisremovesthecopyonthisdevice = 이 기기에 있는 사본을 삭제합니다. 내 저널은 이미 가지고 있는 사본을 그래도 가져올 수 있습니다.

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = 이 기기에 있는 사본을 삭제하므로 내 저널에 전달되지 않습니다.

linux.window.trying = 시도 중…

linux.window.trynow = 지금 시도

linux.window.updates = 업데이트

linux.window.whatiswaiting = 대기 중인 항목

linux.window.wontstartatlogin = 이 컴퓨터에 로그인해도 solstone 앱이 시작되지 않습니다. 앱이 실행 중이 아닐 때는 터미널을 포함해 아무것도 받지 않습니다.

linux.window.yourjournal = 내 저널

linux.window.yourjournal.vc43fd4d5 = 내 · 저널

linux.windows.blocked = 앱이 웹 콘텐츠를 앱의 나머지 부분과 분리해 두는 샌드박스를 시작하지 못했습니다. 옵션을 보려면 solstone 앱에서 "내 저널"을 열고 "상태 확인"을 선택하세요.

linux.windows.cantopen = 지금은 저널 창, glow, 타일을 열 수 없습니다.

linux.windows.fix = 해결하려면 터미널에서 다음 명령을 실행하세요:

linux.windows.glowandtiles = 지금은 glow와 타일을 열 수 없습니다.

linux.windows.inlineall = 지금은 저널 창, glow, 타일을 열 수 없습니다.

linux.windows.inlinejournal = 지금은 내 저널을 자체 창에서 열 수 없습니다.

linux.windows.journalonly = 지금은 내 저널을 자체 창에서 열 수 없습니다.

linux.windows.missing = 이 컴퓨터에 없는 항목: { $names }

linux.windows.notice = 지금은 glow와 타일을 열 수 없습니다. 자세한 내용을 보려면 solstone 앱에서 "내 저널"을 열거나 터미널에서 { $command } 명령을 실행하세요.

linux.windows.unknownpackage = 해결하려면 패키지 관리자로 없는 항목이 들어 있는 패키지를 설치하세요.

linux.windows.offer = 이 컴퓨터에서 웹 콘텐츠를 앱의 나머지 부분과 분리해 두려면 권한이 필요합니다. 앱은 계속 사용할 수 있고, 내 저널은 브라우저에서 열 수 있습니다.

linux.windows.options = 창 설정

linux.windows.permission = 관리자는 사용 중인 linux 로그인 계정에서 앱이 이 창들을 안전하게 시작하도록 허용할 수 있습니다. linux가 dpkg 실행 승인을 요청합니다. dpkg는 창에서 필요할 때 서명된 앱 파일을 확인하는 시스템 서비스를 설치합니다.

linux.windows.updates = 앱은 홈 폴더에 그대로 있습니다. 일반 업데이트에서는 다시 묻지 않습니다.

linux.windows.remove = 관리자는 solstone-window-service 패키지를 제거할 수 있습니다. 제거하면 이 컴퓨터를 쓰는 모든 사람의 창 중 이 서비스를 사용하는 창이 닫힙니다.

linux.windows.approve = 승인 요청

linux.windows.waiting = 이 창들에 필요한 항목 확인 중…

linux.windows.pending = linux가 설정을 마치기를 기다리는 중…

linux.windows.checking = 창 확인 중…

linux.windows.ready = 창이 검사를 통과했습니다. "내 저널 열기"를 선택하거나 glow 또는 타일을 다시 열어 보세요.

linux.windows.cancelled = 설정이 취소되었습니다. 나중에 여기에서 다시 시도할 수 있습니다.

linux.windows.noadmin = linux가 승인을 받지 못했습니다. 관리자에게 도움을 요청한 다음 여기에서 다시 시도하세요.

linux.windows.incomplete = 사용 중인 linux 로그인 계정의 설정이 끝나지 않았습니다. 다시 시도하려면 "상태 확인"을 선택하세요.

linux.windows.failed = 앱이 설정을 마치지 못했습니다. 다시 시도하려면 "상태 확인"을 선택하세요. 도움을 받으려면 support.solstone.app 사이트를 방문하세요.

linux.windows.servicefailed = 이 창들을 시작하는 서비스가 검사를 통과하지 못했습니다. 다시 시도하려면 "상태 확인"을 선택하세요. 도움을 받으려면 support.solstone.app 사이트를 방문하세요.

linux.windows.newer = 이 컴퓨터에 더 새로운 버전의 창 서비스가 있습니다. solstone 앱을 업데이트한 다음 "상태 확인"을 선택하세요.

linux.windows.damaged = 앱이 설정에 사용하는 파일을 검증하지 못했습니다. solstone 앱을 업데이트한 다음 다시 시도하세요. 도움을 받으려면 support.solstone.app 사이트를 방문하세요.

linux.windows.unavailable = 지금은 이 컴퓨터에서 앱이 이 창들을 설정할 수 없습니다. 내 저널은 계속 브라우저에서 사용할 수 있습니다. 도움을 받으려면 support.solstone.app 사이트를 방문하세요.

linux.windows.missingtools = 앱이 설정을 마치는 데 필요한 항목이 이 컴퓨터에 없습니다. 관리자에게 도움을 요청하세요. 자세한 내용은 support.solstone.app 사이트에서 확인하세요.

linux.window.takeoutphotos.setupabove = Google 테이크아웃 사진을 스캔하려면 위의 "내보내기 파일 찾기"에서 내 저널을 연결하세요.

linux.technical.delete = 삭제

linux.shell.lateafternoon = 안녕하세요

linux.folders.software.confirmaction = 가져오기

linux.folders.software.confirmbody = 패키지 안에서 선택한 종류와 범위에 맞는 것은 모두 내 저널로 들어갑니다. 파일이 수천 개에 이를 수 있으며, 나중에 이 옵션을 꺼도 그 파일들은 내 저널에 그대로 남습니다.

linux.folders.software.confirmtitle = 소프트웨어 패키지를 가져오시겠습니까?

linux.folders.software.heading = 소프트웨어 패키지

linux.folders.software.leftout = 제외된 소프트웨어 패키지

linux.folders.software.offnote = 툴킷, 코드 라이브러리, 빌드 결과물은 대개 직접 만든 것이 아니므로, 이 옵션을 켜지 않으면 들어오지 않습니다.

linux.folders.software.onnote = 툴킷, 코드 라이브러리, 빌드 결과물도 들어오지만, 선택한 종류와 범위에 맞는 것만 들어옵니다.

linux.folders.software.showall = { $count }개 모두 보기

linux.folders.software.staysnote = 이미 내 저널에 있는 것은 그대로 남습니다.

linux.folders.software.toggle = 소프트웨어 패키지 가져오기

linux.home.screenlockunseen = 앱이 화면이 언제 잠기는지 알 수 없어서, 화면을 잠가도 화면, 데스크톱 활동, 브라우저 수신이 중지되지 않습니다.

linux.window.nothingwaitingtosync = 동기화 대기 중인 항목 없음
