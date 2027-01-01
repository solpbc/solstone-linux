linux.about.ageday = { $count ->
   *[other] { $formatted } ngày trước
}

linux.about.agehour = { $count ->
   *[other] { $formatted } giờ trước
}

linux.about.ageminute = { $count ->
   *[other] { $formatted } phút trước
}

linux.about.app = ứng dụng máy tính linux

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = journal

linux.about.lastseen = { $journal } · lần cuối kết nối { $age }

linux.about.now = vừa xong

linux.about.unknown = không rõ phiên bản nhật ký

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

linux.addmore.browseall = xem mọi trình nhập trong nhật ký của bạn

linux.addmore.browsealldesc = ứng dụng nhật ký, blog, trò chuyện AI, ghi chú và cơ thể

linux.addmore.checkingstatusnote = đang kiểm tra trạng thái…

linux.addmore.choosefiles = chọn tệp trên máy tính này

linux.addmore.choosefilesdesc = PDF, âm thanh, hình ảnh hoặc bản xuất từ ứng dụng

linux.addmore.devicesunavailable = lúc này không tải được danh sách thiết bị khác đang dùng các nguồn này.

linux.addmore.empty = không có gì khớp với "{ $query }".

linux.addmore.guide = hướng dẫn

linux.addmore.includesfamily = gồm { $member }

linux.addmore.loadingnote = đang kiểm tra nhật ký của bạn…

linux.addmore.localbrowsersdesc = các trang trên những trang web bạn cho phép trong trình duyệt

linux.addmore.localclaudecodedesc = những gì bạn gõ trong Claude Code, câu trả lời trước đó và câu trả lời cuối của mỗi phiên

linux.addmore.localcodexdesc = những gì bạn gõ trong Codex, câu trả lời trước đó và câu trả lời cuối của mỗi phiên

linux.addmore.localfoldersdesc = ghi chú, tài liệu và ảnh từ các thư mục đã chọn

linux.addmore.localobsidiandesc = ghi chú markdown từ vault trên máy

linux.addmore.localscreendesc = màn hình và hoạt động trên máy tính của bạn

linux.addmore.localscreenshotsdesc = ảnh chụp màn hình lưu trên máy tính này

linux.addmore.localterminaldesc = các phiên tmux trên máy tính này

linux.addmore.needsjournal = cần nhật ký

linux.addmore.offlinenote = lúc này không kết nối được tới nhật ký của bạn. nguồn trên máy tính này và nhập tệp vẫn hoạt động.

linux.addmore.openfailed = lúc này không mở được nhật ký của bạn. thử lại.

linux.addmore.openimports = mở bản nhập trong nhật ký của bạn

linux.addmore.opensources = mở phần nguồn trong nhật ký của bạn

linux.addmore.refusednote = nhật ký của bạn ngừng chấp nhận máy tính này. ghép nối lại để xem nguồn kết nối tới nhật ký, trình nhập ứng dụng và nguồn cho thiết bị khác của bạn.

linux.addmore.searcharia = tìm nguồn, ứng dụng và bản nhập

linux.addmore.searchplaceholder = tìm nguồn, ứng dụng hoặc bản xuất

linux.addmore.sectionimports = nhập tệp hoặc từ ứng dụng khác

linux.addmore.sectionlocal = trên máy tính này

linux.addmore.sectionlocalactive = đang hoạt động

linux.addmore.sectionotherdevices = có trên thiết bị khác của bạn

linux.addmore.sectionsyncs = kết nối tới nhật ký của bạn

linux.addmore.servicedownnote = ứng dụng solstone chưa chạy hoặc hiện không phản hồi.

linux.addmore.setup = thiết lập

linux.addmore.unpairednote = kết nối nhật ký để xem nguồn kết nối tới nhật ký, trình nhập ứng dụng và nguồn cho thiết bị khác của bạn.

linux.addmore.unsupportednote = cập nhật nhật ký của bạn để xem nguồn và trình nhập tại đây.

linux.addmore.usedon = đang dùng trên { $devices }

linux.agents.automationwarning = chỉ dùng mục này cho các phiên bạn tự gõ vào. tránh dùng nếu một công cụ khác điều khiển hoặc bọc { $agent } tại đây, vì đầu vào tự động trông giống đầu vào của bạn.

linux.agents.checking = đang kiểm tra phiên…

linux.agents.checkingdetail = đang kiểm tra các phiên { $agent } của bạn…

linux.agents.choicehelper = với "giữ bật", lịch sử hiện có đi vào nhật ký của bạn và nguồn vẫn bật cho các phiên mới. với "nhập một lần", bạn đưa lịch sử hiện có vào một lần và nguồn vẫn tắt.

linux.agents.claudecodebreath = ứng dụng solstone nhận những gì bạn gõ trong Claude Code kèm câu trả lời trước đó, và câu trả lời cuối của mỗi phiên sau khi phiên yên lặng 30 phút. tất cả đi vào nhật ký của bạn. đầu ra công cụ và các phiên không tương tác hoặc SDK không được đưa vào. các câu lệnh cũ hơn bản chép lời Claude Code đang giữ sẽ vào mà không có câu trả lời.

linux.agents.cli.about = quản lý các nguồn phiên Claude Code và Codex

linux.agents.cli.busyline = đang xử lý các phiên { $agent }…

linux.agents.cli.helpwarning = chỉ dùng mục này cho các phiên bạn tự gõ vào. tránh dùng nếu một công cụ khác điều khiển hoặc bọc Claude Code hoặc Codex tại đây, vì đầu vào tự động trông giống đầu vào của bạn.

linux.agents.cli.nonefound = không tìm thấy log phiên Claude Code hoặc Codex ở vị trí thường dùng.

linux.agents.cli.notdetected = không tìm thấy log phiên { $agent } ở vị trí thường dùng.

linux.agents.cli.offabout = tắt nguồn tác nhân lập trình

linux.agents.cli.onabout = bật nguồn tác nhân lập trình (gồm lịch sử hiện có)

linux.agents.cli.onceabout = nhập lịch sử hiện có một lần mà không bật nguồn

linux.agents.cli.oncestarted = đang nhập lịch sử { $agent } của bạn một lần. { $agent } vẫn tắt sau khi xong.

linux.agents.cli.statusabout = hiện các nguồn tác nhân lập trình tìm thấy và trạng thái

linux.agents.cli.statusline = { $agent }: { $state }

linux.agents.cli.turnedoff = { $agent } đang tắt. những gì đã có trong nhật ký của bạn vẫn ở đó.

linux.agents.cli.turnedon = { $agent } đang bật, gồm cả lịch sử hiện có của bạn.

linux.agents.cli.warning = lưu ý: chỉ dùng mục này cho các phiên bạn tự gõ vào. tránh dùng nếu một công cụ khác điều khiển hoặc bọc { $agent } tại đây, vì đầu vào tự động trông giống đầu vào của bạn.

linux.agents.codexbreath = ứng dụng solstone nhận những gì bạn gõ trong Codex kèm câu trả lời trước đó, và câu trả lời cuối của mỗi phiên sau khi phiên yên lặng 30 phút. tất cả đi vào nhật ký của bạn. đầu ra công cụ và các phiên không tương tác hoặc SDK không được đưa vào.

linux.agents.importing = đang nhập lịch sử…

linux.agents.importingdetail = đang nhập lịch sử { $agent } của bạn…

linux.agents.importonce = nhập một lần

linux.agents.keepon = giữ bật

linux.agents.paused = tạm dừng khi ứng dụng solstone đang tạm dừng.

linux.agents.staysinjournal = những gì đã có trong nhật ký của bạn vẫn ở đó nếu bạn tắt mục này.

linux.agents.trouble = gặp sự cố với các phiên { $agent } của bạn. kiểm tra xem log phiên { $agent } có đọc được không và nhật ký của bạn có kết nối được và đã cập nhật chưa, rồi thử lại.

linux.agents.troublesub = không hoàn tất được

linux.agents.turnoff = tắt

linux.agents.waiting = { $count ->
   *[other] { $display } đang chờ đồng bộ
}

linux.bin.solstoneterminal.couldnotinstallsiginthandler = không cài được trình xử lý { $literal1 }: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = không cài được trình xử lý { $literal1 }: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: đường dẫn tệp chạy phải là tuyệt đối

linux.bin.solstoneterminal.nothinghere = { $value1 }: không có gì ở đây

linux.bin.solstoneterminal.stillrunning = { $value1 }: vẫn đang chạy

linux.browser.status.browserconnected = trình duyệt: { $value1 } đã kết nối

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }{ $value1 } trang trình duyệt trên máy tính này đang chờ vào nhật ký của bạn

linux.browser.status.chromeedge = Chrome hoặc Edge

linux.browser.status.ifyouhaventyet = { $ws1 }nếu chưa cài, thêm tiện ích mở rộng solstone vào { $served }: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.clipboard.agentinstructions = ứng dụng solstone cho linux (kho mã: { $repo })
    mã nguồn: { $repository }
    đọc INSTALL.md tại { $install } để xem cách thiết lập và kiến trúc.
    cấu hình: { $config_path }
    đoạn: { $captures_dir }
    log: { $logs }
    dịch vụ: { $service }

linux.control.screenandaudioneedyourdesktopsession = màn hình và âm thanh: cần phiên màn hình nền nhưng chưa có phiên nào đang chạy

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }solstone cho { $literal2 } đã dừng nên terminal vẫn tắt

linux.control.terminalhistorycontinued = { $ws1 }lịch sử terminal: tiếp tục dùng

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }lịch sử terminal: tiếp tục dùng theo ghép nối cũ

linux.control.thesolstoneappdidnotanswerin = ứng dụng solstone không phản hồi kịp. thử lại sau một lát.

linux.control.thesolstoneappisntrunning = { $ws1 }ứng dụng solstone chưa chạy

linux.control.thesolstoneappisntrunningstart = ứng dụng solstone chưa chạy. khởi động ứng dụng rồi thử lại.

linux.control.thesolstoneappisstartingtryagain = ứng dụng solstone đang khởi động. thử lại sau một lát

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }cần bạn xem: liên hệ hỗ trợ

linux.copy.aboutheading = giới thiệu về solstone

linux.copy.aboutmadeby = do { $literal1 } làm.

linux.copy.activityonly = chỉ hoạt động trên máy tính

linux.copy.activityroute = tuyến hoạt động

linux.copy.anythingwaitingsyncstaysthis = mọi thứ đang chờ đồng bộ vẫn ở trên máy tính này. để xem cần làm gì, chạy: { $literal1 }

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = mọi thứ đang chờ đồng bộ vẫn ở trên máy tính này. ứng dụng solstone sẽ thử lại khi kết nối được tới nhật ký của bạn.

linux.copy.appsleftoutofdesktopactivity = ứng dụng không được đưa vào phần hoạt động trên máy tính

linux.copy.appversion = phiên bản ứng dụng

linux.copy.attentioncount = { $count ->
   *[other] { $formatted } cần bạn xem
}

linux.copy.audio = âm thanh

linux.copy.audiointakecancontinue = việc tiếp nhận âm thanh có thể tiếp tục.

linux.copy.availablelogsareshownbelowcheckthenotesforg = các log hiện có ở bên dưới. kiểm tra ghi chú xem có khoảng trống nào không trước khi lưu bản sao.

linux.copy.cancelpairing = dừng ghép nối

linux.copy.checkingstatus = đang kiểm tra trạng thái…

linux.copy.checkstatus = kiểm tra trạng thái

linux.copy.choose = chọn

linux.copy.choosefolder = chọn thư mục

linux.copy.choosefolder.v4cba918b = chọn thư mục…

linux.copy.chooseobsidianvault = chọn vault { $literal1 } của bạn

linux.copy.configfile = tệp cấu hình

linux.copy.confirming = đang xác nhận…

linux.copy.confirmyourjournalsmark = xác nhận dấu nhận biết của nhật ký

linux.copy.connected = đã kết nối tới

linux.copy.connecting = đang kết nối…

linux.copy.connectjournal = kết nối tới nhật ký của bạn

linux.copy.copysaved = đã lưu bản sao.

linux.copy.couldntcheckwhetherallyoursettingsweresaved = không kiểm tra được mọi cài đặt đã lưu chưa. đọc lại cài đặt trước khi thử lại.

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = không kiểm tra được việc tiếp nhận đã tạm dừng chưa. kiểm tra trạng thái trước khi thử lại.

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = không kiểm tra được việc tiếp nhận đã tiếp tục chưa. kiểm tra trạng thái trước khi thử lại.

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = không kiểm tra được việc ghép nối đã xong chưa. kiểm tra trạng thái trước khi thử lại.

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = không mở được liên kết đó. truy cập { $literal1 } hoặc gửi email tới { $literal2 }.

linux.copy.couldntopenthesolstonewindow = không mở được cửa sổ solstone

linux.copy.couldntopenthesolstonewindowopenxfordetails = không mở được cửa sổ solstone. mở { $path } để xem chi tiết.

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = không mở được trình duyệt. thử lại, hoặc mở nhật ký của bạn từ địa chỉ thường dùng.

linux.copy.couldntpauseintaketryagain = không tạm dừng tiếp nhận được. thử lại.

linux.copy.couldntreadthelogfilestryagain = không đọc được tệp log. thử lại.

linux.copy.couldntreadthelogstryagain = không đọc được log. thử lại.

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = không đọc được trạng thái của ứng dụng solstone. kiểm tra xem ứng dụng có đang chạy không, rồi thử lại.

linux.copy.couldntreadyoursettingstryagainbeforemaking = không đọc được cài đặt của bạn. thử lại trước khi thay đổi.

linux.copy.couldntrestartthesolstoneappcheckthedetails = không khởi động lại được ứng dụng solstone. kiểm tra chi tiết rồi thử lại.

linux.copy.couldntresumeintaketryagain = không tiếp tục tiếp nhận được. thử lại.

linux.copy.couldntsaveactivityintaketryagain = không lưu được cài đặt tiếp nhận hoạt động. thử lại.

linux.copy.couldntsaveallyoursettingsyoureditsarestill = không lưu được mọi cài đặt của bạn. các thay đổi vẫn còn ở đây. thử lại.

linux.copy.couldntsavethecopytrysavingtoanotherfolder = không lưu được bản sao. thử lưu vào thư mục khác.

linux.copy.couldntsaveyouranswertryagain = không lưu được câu trả lời của bạn. thử lại.

linux.copy.couldntsaveyoursettingscheckthedetailsthent = không lưu được cài đặt của bạn. kiểm tra chi tiết rồi thử lại.

linux.copy.couldntstartthesolstoneappcheckthedetailsth = không khởi động được ứng dụng solstone. kiểm tra chi tiết rồi thử lại.

linux.copy.couldntverify = không xác minh được

linux.copy.couldntverifyjournalso = không xác minh được nhật ký của bạn nên chưa có gì kết nối. thử lại, hoặc dán liên kết ghép nối.

linux.copy.couldntworkoutthismarksotheresnothingtoco = không tính ra được dấu nhận biết này nên không có gì để đối chiếu. ghép nối hiện tại vẫn giữ nguyên.

linux.copy.couldntworkoutyourjournalsmarksotheresnot = không tính ra được dấu nhận biết của nhật ký đó nên không có gì để đối chiếu. lấy liên kết ghép nối mới từ nhật ký của bạn rồi thử lại.

linux.copy.countwaitingsync = { $count } đang chờ đồng bộ

linux.copy.d1 = khi mục này đang bật, ứng dụng solstone nhận ảnh chụp màn hình bạn chụp trên máy tính này, và nhật ký của bạn giữ từng ảnh theo đúng phút bạn chụp.

linux.copy.d10 = một số công cụ chụp ảnh màn hình chỉ lưu khi bạn yêu cầu, và ảnh chưa được lưu sẽ không vào nhật ký.

linux.copy.d15 = tìm hiểu thêm về mục này

linux.copy.d8 = không tìm thấy thư mục Chụp màn hình trên máy tính này. chọn thư mục lưu ảnh chụp màn hình của bạn.

linux.copy.d8pickertitle = chọn thư mục lưu ảnh chụp màn hình của bạn

linux.copy.desktopactivity = hoạt động trên máy tính

linux.copy.desktopactivityisonwheneverthesolstoneapptak = hoạt động trên máy tính luôn bật khi ứng dụng solstone nhận màn hình của bạn, và tạm dừng sẽ tạm dừng cả hai. ứng dụng solstone nhận ứng dụng, tiêu đề cửa sổ, địa chỉ web và thời gian hoạt động hoặc nghỉ mà bạn chia sẻ với ứng dụng, và tất cả đi vào nhật ký của bạn.

linux.copy.doesthismatchyourjournal = có khớp với nhật ký của bạn không?

linux.copy.drawcursor = hiện con trỏ chuột

linux.copy.enterawholenumbergreaterthan0 = nhập số nguyên lớn hơn 0.

linux.copy.foundjournalthiscomputer = đã tìm thấy nhật ký của bạn trên máy tính này

linux.copy.from = từ { $folder }

linux.copy.getafreshlink = lấy liên kết mới

linux.copy.gethelp = nhận trợ giúp

linux.copy.healthdetails = chi tiết tình trạng

linux.copy.heldinvitechecking = đang kiểm tra…

linux.copy.heldinvitediscard = bỏ lời mời

linux.copy.heldinviteneedsupdatebody = lời mời này cần phiên bản nhật ký mới hơn có hỗ trợ chia sẻ. lời mời vẫn được lưu trên thiết bị này nên bạn không cần nhờ gửi lại. cập nhật nhật ký xong thì thử lại.

linux.copy.heldinviteneedsupdatetitle = nhật ký của bạn chưa mở được lời mời này

linux.copy.heldinvitenotreadybody = nhật ký của bạn vẫn đang được thiết lập hoặc khôi phục. lời mời vẫn được lưu trên thiết bị này nên bạn không cần nhờ gửi lại. hoàn tất trong nhật ký rồi thử lại.

linux.copy.heldinvitenotreadytitle = nhật ký của bạn chưa sẵn sàng

linux.copy.heldinvitestillneedsupdate = vừa kiểm tra xong. nhật ký của bạn vẫn chưa mở được lời mời này.

linux.copy.heldinvitestillnotready = vừa kiểm tra xong. nhật ký của bạn vẫn đang được thiết lập hoặc khôi phục.

linux.copy.heldinviteunreachable = lúc này không kiểm tra được nhật ký của bạn. lời mời vẫn được lưu trên thiết bị này. thử lại sau một lát.

linux.copy.help = trợ giúp

linux.copy.helpreport = báo sự cố

linux.copy.intake = việc tiếp nhận

linux.copy.intakeisntrunning = việc tiếp nhận chưa chạy.

linux.copy.intakeispauseduntilyouresume = việc tiếp nhận đang tạm dừng cho đến khi bạn tiếp tục.

linux.copy.intakeisrunning = việc tiếp nhận đang chạy.

linux.copy.journal = journal

linux.copy.journal3 = nhật ký của bạn

linux.copy.journaldetails = chi tiết nhật ký

linux.copy.journallinkinvalidbody = sao chép toàn bộ liên kết từ cuộc trò chuyện rồi mở lại.

linux.copy.journallinkinvalidtitle = liên kết nhật ký này không hợp lệ.

linux.copy.journalneedsupdatebeforeit = nhật ký của bạn cần cập nhật trước khi nhận được các ghi chú này. các ghi chú đang chờ trên máy tính này.

linux.copy.journalsetupaction = thiết lập nhật ký trên máy tính này

linux.copy.journalsetupfailed = không chuẩn bị được nhật ký của bạn. chạy { $literal1 } trong terminal để xem cần xử lý gì.

linux.copy.journalsetupinbrowser = hoàn tất thiết lập trong trình duyệt.

linux.copy.journalsetupinstall = cài journal

linux.copy.journalsetupnotinstalled = journal chưa được cài trên máy tính này.

linux.copy.journalsetupopenfailed = nhật ký của bạn đã chuẩn bị xong, nhưng trình duyệt không mở. chạy { $literal1 } trong terminal để hoàn tất thiết lập.

linux.copy.journalsetuppreparing = đang chuẩn bị nhật ký của bạn…

linux.copy.keepdesktopactivityonwhilepaused = giữ hoạt động trên máy tính bật khi tạm dừng

linux.copy.lastchecked = kiểm tra lần cuối

linux.copy.lastdelivery = gửi lần cuối

linux.copy.lastdeliveryvalue = gửi lần cuối: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = linux không phân loại cửa sổ riêng tư.

linux.copy.mark = dấu nhận biết

linux.copy.markunavailable = dấu nhận biết không có sẵn

linux.copy.markunavailablesecond = không có sẵn

linux.copy.moveit = chuyển vào

linux.copy.movesolstonetmux = chuyển solstone cho { $literal1 } vào?

linux.copy.needahandreachahumanwerehappytohelp = cần trợ giúp? liên hệ với sol pbc, luôn sẵn lòng hỗ trợ.

linux.copy.needattention = cần bạn xem

linux.copy.needsattention = cần bạn xem

linux.copy.newpairingcancelled = đã dừng ghép nối mới

linux.copy.newpairingcancelledyourcurrentpairingstaysin = đã dừng ghép nối mới. ghép nối hiện tại vẫn giữ nguyên.

linux.copy.nologfilesareavailableyettryagainafterusing = chưa có tệp log nào. thử lại sau khi dùng ứng dụng.

linux.copy.norecentlogsareavailableyettryagainafterusi = chưa có log gần đây nào. thử lại sau khi dùng ứng dụng.

linux.copy.notesprogress = { $count ->
   *[other] { $sent }/{ $found } ghi chú trong nhật ký của bạn
}

linux.copy.nothingthiscomputerhaskept = những gì máy tính này đang giữ chưa hề đi tới nhật ký đó qua liên kết này. có thể bạn đã dán nhầm liên kết, hoặc có sự cố. lấy liên kết ghép nối mới từ nhật ký của bạn rồi thử lại, hoặc gửi email tới { $literal1 } để sol pbc hỗ trợ.

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = những gì đang chờ sẽ không đi vào nhật ký cho đến khi bạn xác nhận.

linux.copy.noticealerts = thông báo trên máy tính này

linux.copy.noticealertsoff = đang tắt. bật mục này để nhận biểu ngữ trên màn hình nền qua phiên màn hình nền của bạn.

linux.copy.noticealertson = đang bật. thông báo mới hiện thành biểu ngữ trên màn hình nền.

linux.copy.noticeapionly = lịch sử thông báo chưa sẵn sàng trong nhật ký của bạn. cập nhật nhật ký để mở tại đây.

linux.copy.noticedenied = máy tính này không mở được lịch sử thông báo.

linux.copy.noticeheadless = bản cài dòng lệnh không có màn hình nền không hiện biểu ngữ. hãy mở lịch sử thông báo trong nhật ký của bạn.

linux.copy.noticehistory = lịch sử thông báo

linux.copy.noticehistorybody = mở các thông báo đã lưu trong nhật ký của bạn.

linux.copy.noticehistoryopen = mở lịch sử thông báo

linux.copy.noticelocked = mở khóa nhật ký của bạn, rồi thử lại lịch sử thông báo.

linux.copy.noticeportal = một số màn hình nền linux không mở ứng dụng khi bạn nhấp vào biểu ngữ. nếu nhấp mà không có gì xảy ra, mở lịch sử thông báo tại đây.

linux.copy.noticesection = thông báo

linux.copy.noticeunavailable = không có dịch vụ thông báo màn hình nền nào phản hồi trong phiên này. lịch sử thông báo vẫn dùng được tại đây.

linux.copy.noticeunsupported = nhật ký của bạn chưa có lịch sử thông báo.

linux.copy.notpaired = chưa ghép nối

linux.copy.notpresented = không · hiển thị

linux.copy.notreachingyourjournalrightnow = hiện không kết nối được tới nhật ký của bạn

linux.copy.notthisdevice = không có trên thiết bị này

linux.copy.notyet = chưa

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = nhật ký của bạn đã có vault tên { $vault } từ thiết bị khác. nếu bạn tiếp tục, thay đổi từ cả hai thiết bị sẽ đi vào nhật ký của bạn.

linux.copy.obsidianwarningdate = nhật ký của bạn đã có vault tên { $vault } từ thiết bị khác, cập nhật lần cuối { $date }. nếu bạn tiếp tục, thay đổi từ cả hai thiết bị sẽ đi vào nhật ký của bạn.

linux.copy.obsidianwarningdevice = nhật ký của bạn đã có vault tên { $vault } từ { $device }. nếu bạn tiếp tục, thay đổi từ cả hai thiết bị sẽ đi vào nhật ký của bạn.

linux.copy.obsidianwarningdevicedate = nhật ký của bạn đã có vault tên { $vault } từ { $device }, cập nhật lần cuối { $date }. nếu bạn tiếp tục, thay đổi từ cả hai thiết bị sẽ đi vào nhật ký của bạn.

linux.copy.off = đang tắt

linux.copy.offmeansnonethreegoes = tắt nghĩa là không mục nào trong ba mục đi vào nhật ký của bạn, dù màn hình nền đang làm gì.

linux.copy.ofinyourjournal = { $done }/{ $total } trong nhật ký của bạn

linux.copy.omittedbytes = { $count ->
   *[other] { $break }[đã bỏ qua { $formatted } byte]{ $break }
}

linux.copy.on = đang bật

linux.copy.openthenetworkappinyourjournalandgetapairi = mở trang kết nối mạng trong nhật ký của bạn và lấy liên kết ghép nối.

linux.copy.openyourjournal = mở nhật ký của bạn

linux.copy.otherfilesinstaywheretheyare = các tệp khác trong { $folder } vẫn ở nguyên chỗ cũ.

linux.copy.pairadevice = ghép nối thiết bị

linux.copy.pairagain = ghép nối lại

linux.copy.pairing = đang ghép nối…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = đã dừng ghép nối. lấy liên kết ghép nối mới từ nhật ký của bạn khi bạn sẵn sàng.

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = không ghép nối được. lấy liên kết ghép nối mới từ nhật ký của bạn rồi thử lại.

linux.copy.pairinglink = liên kết ghép nối

linux.copy.partthisvaultcant = một phần của vault này không đọc được. kiểm tra quyền của các thư mục bên trong vault. phần còn lại của vault vẫn tiếp tục đi vào nhật ký của bạn.

linux.copy.pasteapairinglinkfromyourjournal = dán liên kết ghép nối từ nhật ký của bạn.

linux.copy.pastepairinglink = dán liên kết ghép nối

linux.copy.pause = tạm dừng

linux.copy.paused = đã tạm dừng

linux.copy.pausing = đang tạm dừng…

linux.copy.quit = thoát solstone

linux.copy.quitfailed = không dừng được ứng dụng solstone. thử lại.

linux.copy.readinglogs = đang đọc log…

linux.copy.readrecentlogs = đọc log gần đây

linux.copy.readsettingsagain = đọc lại cài đặt

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = đọc các log bên dưới, rồi chọn có lưu bản sao không.

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = đọc log gần đây của ứng dụng solstone trước khi lưu bản sao cho báo cáo hỗ trợ. không có gì được gửi từ đây.

linux.copy.recentlogs = log gần đây

linux.copy.restarting = đang khởi động lại…

linux.copy.restartneeded = cần khởi động lại

linux.copy.restartthesolstoneapp = khởi động lại ứng dụng solstone

linux.copy.resume = tiếp tục

linux.copy.resuming = đang tiếp tục…

linux.copy.s1 = ảnh chụp màn hình

linux.copy.s10counting = đang kiểm tra…

linux.copy.s10today = bắt đầu từ hôm nay

linux.copy.s11 = chọn lùi lại bao xa để bắt đầu, rồi đưa vào nhật ký.

linux.copy.s12 = không đếm được ảnh chụp màn hình của bạn.

linux.copy.s14 = ảnh chụp màn hình đã có trong nhật ký của bạn vẫn ở đó nếu bạn xóa khỏi thư mục.

linux.copy.s15 = những gì đã có trong nhật ký của bạn vẫn ở đó khi bạn tạm dừng hoặc tắt mục này.

linux.copy.s16computer = ảnh chụp màn hình bạn chụp khi đang tạm dừng sẽ không vào nhật ký.

linux.copy.s17 = ảnh chụp màn hình đã có trong nhật ký của bạn sẽ không được đưa vào lại.

linux.copy.s19 = đang chờ vào nhật ký của bạn

linux.copy.s21 = đang chờ cập nhật nhật ký. ảnh chụp màn hình chờ trên máy tính này.

linux.copy.s22 = thư mục

linux.copy.s23 = chỉ những gì ứng dụng solstone nhận ra là ảnh chụp màn hình mới vào nhật ký.

linux.copy.s7 = từ trước hôm nay

linux.copy.s9 = bạn sẽ thấy có bao nhiêu ảnh chụp màn hình trước khi có ảnh nào vào nhật ký.

linux.copy.saveacopy = lưu bản sao…

linux.copy.savesettings = lưu cài đặt

linux.copy.saving = đang lưu…

linux.copy.savingcopy = đang lưu bản sao…

linux.copy.savingwritesexactlythepreviewabove = lưu sẽ ghi đúng nội dung xem trước ở trên.

linux.copy.screen = màn hình

linux.copy.screenandaudioarepauseduntilyouresumedesktop = màn hình và âm thanh đang tạm dừng cho đến khi bạn tiếp tục. hoạt động trên máy tính vẫn tiếp tục.

linux.copy.screenandaudiostillpausedesktopactivitykeeps = nếu bật mục này, tạm dừng sẽ dừng nguồn màn hình và âm thanh nhưng vẫn giữ hoạt động trên máy tính bật.

linux.copy.screenaudiodesktopactivity = màn hình, âm thanh và hoạt động trên máy tính

linux.copy.screenintakeiswaiting = việc tiếp nhận màn hình đang chờ

linux.copy.screenshotslookback76 = 30 ngày qua

linux.copy.screenshotslookback77 = 6 tháng qua

linux.copy.screenshotslookback78 = năm qua

linux.copy.screenshotslookback79 = tất cả

linux.copy.screenshotslookback80 = không lấy gì từ trước hôm nay

linux.copy.screenshotsprogress = { $count ->
   *[other] { $done }/{ $total } ảnh chụp màn hình trong nhật ký của bạn
}

linux.copy.seconds = giây

linux.copy.segmentinterval = khoảng thời gian đoạn

linux.copy.settings = cài đặt

linux.copy.settingsactivityonlyhelp = chỉ hoạt động trên máy tính, màn hình và âm thanh tắt.

linux.copy.settingssaved = đã lưu cài đặt.

linux.copy.solstoneappcantread = ứng dụng solstone không đọc được vault này. kiểm tra xem thư mục vault có còn ở đó không và ổ đĩa chứa vault có đang kết nối không. không có gì thay đổi trong nhật ký của bạn khi chưa truy cập được vault.

linux.copy.solstoneappcouldntsave = ứng dụng solstone không lưu được vị trí đọc của vault này. kiểm tra xem máy tính này còn dung lượng trống không.

linux.copy.solstoneappdidntfind = ứng dụng solstone không tìm thấy vault nào trên máy tính này. hãy chọn thư mục của vault.

linux.copy.solstoneapptakesnotesone = ứng dụng solstone nhận các ghi chú trong một vault trên máy tính này. tất cả đi vào nhật ký của bạn, rồi từng ghi chú đi vào khi thay đổi. vault của bạn vẫn giữ nguyên.

linux.copy.somenotescouldntgo = một số ghi chú không vào được nhật ký của bạn. ứng dụng solstone sẽ thử lại vào lần khởi động tiếp theo.

linux.copy.somethingansweredinsteadjournal = một nơi khác đã phản hồi thay vì nhật ký của bạn

linux.copy.somethingansweredthiscomputerat = một nơi khác đã phản hồi máy tính này tại { $address }, và đó không phải nhật ký mà máy tính này đã ghép nối. có thể một thiết bị khác đang dùng địa chỉ đó, hoặc chính nhật ký của bạn nếu danh tính đã được đặt lại. nếu dấu nhận biết dưới "nơi đã phản hồi" khớp với dấu nhận biết nhật ký đang hiện, hãy ghép nối lại máy tính này.

linux.copy.somethingansweredthiscomputerthrough = một nơi khác đã phản hồi máy tính này qua máy chủ chuyển tiếp, và đó không phải nhật ký mà máy tính này đã ghép nối. điều này kém chắc chắn hơn kết nối trực tiếp.

linux.copy.starting = đang khởi động…

linux.copy.startpaused = khởi động ở trạng thái tạm dừng

linux.copy.startthesolstoneapp = khởi động ứng dụng solstone

linux.copy.statusunavailable = trạng thái không có sẵn

linux.copy.syncingjournal = đang đồng bộ với nhật ký của bạn…

linux.copy.takestmuxsessionsallit = nhận các phiên { $literal1 } của bạn, và tất cả đi vào nhật ký của bạn. cần có { $literal1 } trên máy tính này, dùng được qua { $literal2 } và cả khi không có màn hình nền.

linux.copy.terminal = terminal

linux.copy.thatdoesntmatch = không khớp

linux.copy.thatfolderisntobsidian = thư mục đó không phải vault { $literal1 } nên ứng dụng solstone chưa thêm. chọn đúng thư mục của vault.

linux.copy.thatfoldersnamecan = tên thư mục đó không dùng làm tên vault trong nhật ký của bạn được. đổi tên thư mục rồi thử lại.

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = ứng dụng solstone không đọc được liên kết ghép nối đó. lấy liên kết ghép nối mới từ nhật ký của bạn rồi thử lại.

linux.copy.thefolderisntonthiscomputer = thư mục { $folder } không còn trên máy tính này nữa.

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[bản xem trước log đã bị giới hạn; có thể còn thêm nội dung log]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = ghép nối đã thay đổi trong lúc bạn kiểm tra dấu nhận biết. kiểm tra dấu nhận biết hiện tại trước khi xác nhận.

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = hiện không có mã ghép nối nào còn hiệu lực. lấy liên kết ghép nối mới từ nhật ký của bạn rồi thử lại.

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = thay đổi ở mục "chỉ hoạt động trên máy tính" có hiệu lực ở lần khởi động tiếp theo của ứng dụng solstone.

linux.copy.thesolstoneappcannowconnecttoyourjournal = ứng dụng solstone giờ đã kết nối được tới nhật ký của bạn.

linux.copy.thesolstoneapphasntansweredyetcheckforades = ứng dụng solstone chưa phản hồi. kiểm tra xem có câu hỏi chia sẻ màn hình nền nào không, rồi kiểm tra trạng thái.

linux.copy.thesolstoneapprestartedwithyoursavedsettings = ứng dụng solstone đã khởi động lại với các cài đặt đã lưu của bạn.

linux.copy.thewindowcouldntstartopenxfordetails = cửa sổ không khởi động được. mở { $path } để xem chi tiết.

linux.copy.thewindowcouldntstarttryopeningitagain = cửa sổ không khởi động được. thử mở lại.

linux.copy.thewindowneedsgtk46ornewercouldntloadits = cửa sổ cần { $literal1 } 4.6 trở lên. không tải được các thư viện màn hình nền. mở { $path } để xem chi tiết.

linux.copy.thisisjournal = đây là nhật ký của bạn

linux.copy.thismovessolstonetmuxinto = thao tác này chuyển solstone cho { $literal1 } vào ứng dụng này, và bản cũ sẽ dừng vĩnh viễn. phần còn đang chờ sẽ đi vào nhật ký của bạn qua ứng dụng này, còn phần nào không gửi được vẫn ở trên máy tính này. nếu ứng dụng này chưa ghép nối, ứng dụng sẽ ghép nối với nhật ký mà solstone cho { $literal1 } đang dùng.

linux.copy.thisstartsthesolstoneappnow = nút này khởi động ứng dụng solstone ngay. chỉ mở cửa sổ này sẽ không bắt đầu tiếp nhận.

linux.copy.thisstartsthesolstoneappnowandatsigninopen = nút này khởi động ứng dụng solstone ngay và khi bạn đăng nhập máy tính. chỉ mở cửa sổ này sẽ không bắt đầu tiếp nhận.

linux.copy.toolargebring = quá lớn để đưa vào

linux.copy.tryagain = thử lại

linux.copy.turningthisoffstopsbringing = tắt mục này sẽ ngừng đưa các thay đổi vào nhật ký. những gì đã có trong nhật ký của bạn vẫn ở đó, và phần đang chờ vẫn ở trên máy tính này cho đến khi bạn bật lại.

linux.copy.turnoff = tắt

linux.copy.unavailable = không có sẵn

linux.copy.updateshow = khi bật cập nhật tự động, ứng dụng cập nhật cùng với nhật ký của bạn nếu trình cài đặt solstone đã thiết lập cả hai trên máy tính này. nếu không, chạy lại trình cài đặt solstone với --upgrade.

linux.copy.updatesjournalversion = phiên bản nhật ký

linux.copy.usethisvault = dùng vault này

linux.copy.vault = vault

linux.copy.vaultsthiscomputer = vault trên máy tính này

linux.copy.vaultwiththisnameis = đã có một vault cùng tên trong nhật ký của bạn

linux.copy.versionvalue = phiên bản ứng dụng: { $value }

linux.copy.viewdetails = xem chi tiết

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = đang chờ ứng dụng solstone phản hồi. nếu màn hình nền hỏi bạn muốn chia sẻ gì, hãy chọn ở đó.

linux.copy.waitingforyoutoconfirmyourjournalsmark = đang chờ bạn xác nhận dấu nhận biết của nhật ký

linux.copy.waitingjournalupdate = đang chờ cập nhật nhật ký

linux.copy.waitingreachjournal = đang chờ kết nối tới nhật ký của bạn

linux.copy.waitingtosync = đang chờ đồng bộ

linux.copy.waitingvalue = đang chờ đồng bộ: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = địa chỉ web (bật trợ năng trên màn hình nền)

linux.copy.whatanswered = nơi đã phản hồi

linux.copy.windowtitles = tiêu đề cửa sổ

linux.copy.windowtitlesleftoutofdesktopactivity = tiêu đề cửa sổ không được đưa vào phần hoạt động trên máy tính

linux.copy.yesthisismyjournal = đúng, đây là nhật ký của tôi

linux.copy.your = của bạn

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = ghép nối hiện tại vẫn giữ nguyên cho đến khi bạn xác nhận dấu nhận biết này.

linux.copy.yourjournalnotsetupyet = nhật ký của bạn, chưa thiết lập

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = đã xác nhận dấu nhận biết của nhật ký, nhưng ứng dụng solstone không khởi động lại được. thử lại.

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = đã xác nhận dấu nhận biết của nhật ký, nhưng ứng dụng solstone cần bạn xem. kiểm tra chi tiết rồi thử lại.

linux.copy.yourjournalsmarkunavailablerightnow = dấu nhận biết của nhật ký, hiện không có sẵn

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = đã lưu cài đặt của bạn, nhưng ứng dụng solstone không khởi động lại được. thử lại.

linux.copy.yoursettingsaresavedrestartthesolstoneappto = đã lưu cài đặt của bạn. khởi động lại ứng dụng solstone để dùng ngay.

linux.copy.yoursettingschangedoutsidethiswindowreadthem = cài đặt của bạn đã thay đổi bên ngoài cửa sổ này. đọc lại trước khi lưu.

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = bạn đã cho biết dấu nhận biết này không khớp với dấu nhận biết nhật ký đang hiện. ghép nối hiện tại vẫn giữ nguyên. lấy liên kết ghép nối mới từ nhật ký của bạn, hoặc gửi email tới { $literal1 } để sol pbc hỗ trợ.

linux.desktop.anothercopyisalreadyrunning = một bản khác của ứng dụng solstone đang chạy (đang giữ { $busname }) nên bản này không khởi chạy. để kiểm tra, chạy: { $statuscommand }

linux.desktop.clipboardcommandexitedunsuccessfully = lệnh bảng nhớ tạm thoát không thành công

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = không mở được nhật ký của bạn. chờ ứng dụng solstone kết nối lại rồi thử lại.

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = không sao chép được. chạy `{ $literal1 } about` để chọn và sao chép các phiên bản của bạn.

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = không sao chép được khi thiếu { $value1 }. cài { $value1 }, hoặc chạy `{ $literal1 } about` để chọn và sao chép các phiên bản của bạn.

linux.desktop.observercommandmustberoutedbytherunloopowne = lệnh thành phần tiếp nhận phải đi qua tiến trình giữ vòng lặp chạy

linux.doctor.cantreachyourdesktopxlogoutandbackintore = không kết nối được tới màn hình nền ({ $value1 }); đăng xuất khỏi máy tính rồi đăng nhập lại để khôi phục

linux.doctor.couldnotreachthesessionbustocheckthepaneli = không kết nối được tới session bus để kiểm tra biểu tượng trên thanh hệ thống

linux.doctor.couldnotreadloginsessionsx = không đọc được phiên đăng nhập máy tính: { $error }

linux.doctor.couldnotstarttheprobex = không bắt đầu được kiểm tra thử: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = chưa đặt { $literal1 }; khởi chạy { $literal2 } từ phiên đồ họa { $literal3 }

linux.doctor.failedcount = { $count ->
   *[other] { $count } không đạt
}

linux.doctor.followingsessionxwayland = đang theo phiên { $session } (wayland)

linux.doctor.followingsessionxx11onx = đang theo phiên { $session } (x11 trên { $display })

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 } cần một tiện ích mở rộng; chạy { $literal2 }

linux.doctor.gstreamerelements = { $count ->
   *[other] thiếu thành phần { $literal1 } { $elements }; cài các gói plugin { $literal2 }, good và base
}

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = không khởi tạo được { $literal1 }: { $error }; cài { $literal1 } 1.x

linux.doctor.label.desktopsession = phiên màn hình nền

linux.doctor.label.fail = không đạt

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = —

linux.doctor.label.ok = ok

linux.doctor.label.panelicon = biểu tượng trên thanh hệ thống

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = loại phiên

linux.doctor.label.synchealth = tình trạng đồng bộ

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = cảnh báo

linux.doctor.label.windows = cửa sổ ứng dụng

linux.doctor.label.x11capture = tiếp nhận x11

linux.doctor.nodesktopsessionofyoursonthis = không có phiên màn hình nền nào của bạn trên máy tính này; màn hình và âm thanh cần một phiên

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = không có phiên màn hình nền nào của bạn trên máy tính này; màn hình và âm thanh chờ đến khi bạn đăng nhập tại đây (phiên đăng nhập từ xa không được tính)

linux.doctor.notapplicablenognomeshellonthesessionbus = không áp dụng (không có { $literal1 } Shell trên session bus)

linux.doctor.notapplicablenox11display = không áp dụng (không có màn hình { $literal1 })

linux.doctor.notapplicablewaylandsession = không áp dụng (phiên wayland)

linux.doctor.notregisterednotneededonx11usingximagesrc = chưa đăng ký; không cần trên { $literal1 } (đang dùng { $literal2 })

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = ok{ $ws1 }đăng ký trình duyệt{ $ws2 }chrome, chromium, edge và firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = ok{ $ws1 }firefox (snap){ $ws2 }được phép khởi chạy ứng dụng solstone

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = ok{ $ws1 }firefox (snap){ $ws2 }hỏi bạn một lần để cho phép khởi chạy ứng dụng solstone

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = chưa đăng ký { $literal1 } trên session bus; cài hoặc khởi chạy { $literal2 }

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = đã đăng ký { $literal1 } trên session bus

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = pipewiresrc, vp8enc và webmmux có sẵn

linux.doctor.probepanickedinspectservicelogsandretry = kiểm tra thử gặp panic; xem log dịch vụ rồi thử lại

linux.doctor.pulseaudiocompatibleserverreachable = kết nối được tới máy chủ tương thích với { $literal1 }

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = không kết nối được tới máy chủ tương thích với { $literal1 }: { $error }; khởi chạy { $literal2 } Pulse hoặc { $literal1 }

linux.doctor.screenaudioanddesktopactivityareoff = màn hình, âm thanh và hoạt động trên máy tính đang tắt

linux.doctor.sessionbusprobefailedxstartagraphicalsession = không kiểm tra thử được session bus: { $error }; mở phiên đồ họa và đảm bảo đã cài { $literal1 }

linux.doctor.sessionbusunreachablexstartagraphicalsession = không kết nối được tới session bus: { $error }; mở phiên đồ họa và đảm bảo đã cài { $literal1 }

linux.doctor.summary = { $ws1 }doctor: 10 kiểm tra, { $failed }, { $warnings }

linux.doctor.systemctlusernotreachableruninsideasystemdus = không kết nối được tới { $literal1 }; chạy bên trong phiên systemd của người dùng

linux.doctor.systemctlusernotreachablexruninsideasystemd = không kết nối được tới { $literal1 }: { $error }; chạy bên trong phiên systemd của người dùng

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = tiện ích mở rộng { $literal1 } đã cài nhưng đang tắt; chạy { $literal2 }

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = tiện ích mở rộng { $literal1 } đang bật nhưng chưa có biểu tượng trên thanh hệ thống; đăng xuất khỏi máy tính rồi đăng nhập lại nếu vẫn thiếu

linux.doctor.thepaneliconextensionisinstalledlogoutandba = đã cài tiện ích mở rộng cho biểu tượng trên thanh hệ thống; đăng xuất khỏi máy tính rồi đăng nhập lại để hoàn tất

linux.doctor.thisdesktopcanshowthepanelicon = màn hình nền này hiện được biểu tượng trên thanh hệ thống

linux.doctor.timedoutafter2schecktheuserdbussessionand = hết thời gian chờ sau 2 giây; kiểm tra phiên D-Bus của người dùng và { $literal1 }

linux.doctor.unrecognizedsessiontypexwaylandorx11required = không nhận ra loại phiên "{ $value }"; cần { $literal1 } hoặc { $literal2 }

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = cảnh báo{ $ws1 }đăng ký trình duyệt{ $ws2 }thiếu hoặc đã cũ đối với { $value1 }; khởi chạy ứng dụng solstone để tạo lại

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = cảnh báo{ $ws1 }chromium (snap){ $ws2 }không kết nối được tới ứng dụng solstone; bản snap của chromium không khởi chạy ứng dụng được. dùng chrome, edge hoặc firefox

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = cảnh báo{ $ws1 }firefox (snap){ $ws2 }hỏi bạn một lần để cho phép khởi chạy ứng dụng solstone; doctor không đọc được câu trả lời của bạn

linux.doctor.warnfirefoxsnaprefusedaskagain = cảnh báo{ $ws1 }firefox (snap){ $ws2 }bạn đã chọn không cho firefox khởi chạy ứng dụng solstone nên không có gì từ firefox được đưa vào. để được hỏi lại, chạy:{ $ws3 }{ $command }

linux.doctor.warningcount = { $count ->
   *[other] { $count } cảnh báo
}

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = cảnh báo{ $ws1 }{ $id }{ $ws1 }không kết nối được tới ứng dụng solstone từ bên trong flatpak; dùng chrome, edge hoặc firefox cài ngoài flatpak

linux.doctor.wayland = wayland

linux.doctor.windows.ok = các kiểm tra cho glow, ô và cửa sổ journal đã đạt

linux.doctor.windows.other = doctor không biết được glow, ô và cửa sổ journal có mở được không. xem trợ giúp tại { $url }

linux.doctor.windows.otherjournal = doctor không biết được cửa sổ journal có mở được không. xem trợ giúp tại { $url }

linux.doctor.windows.othertiles = doctor không biết được glow và ô có mở được không. xem trợ giúp tại { $url }

linux.doctor.x11randrandximagesrcavailable = { $literal1 } RandR và { $literal2 } có sẵn

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = { $literal1 } RandR không có sẵn: { $error }; kiểm tra { $literal2 } và hỗ trợ RandR trên X server

linux.doctor.x11usingximagesrccapture = x11 (đang dùng { $literal1 })

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 }; kiểm tra xem { $literal1 } có đang chạy không

linux.doctor.xdgsessiontypenotsetwaylandor = chưa đặt { $literal1 }; cần { $literal2 } hoặc { $literal3 }

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = thiếu { $literal1 }; cài gói plugin good của { $literal2 }

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = phiên màn hình nền của bạn không phải phiên ở phía trước màn hình; màn hình và âm thanh chờ cho đến khi đúng phiên

linux.export.savingfromjournal = đang lưu bản sao từ nhật ký của bạn.

linux.folders.addfolder = thêm thư mục

linux.folders.addfolderplus = + thêm thư mục

linux.folders.allfolders = tất cả thư mục

linux.folders.alreadyadded = đã thêm { $folder } rồi.

linux.folders.backfillstatus = những ngày cũ hơn được xử lý sau những ngày gần đây. xem tiến độ tại trang trạng thái trong nhật ký của bạn.

linux.folders.bringinmany = đưa vào { $count } mục

linux.folders.bringinolder = đưa các tệp cũ hơn vào

linux.folders.bringinone = đưa vào 1 mục

linux.folders.cantreadmany = không đọc được { $count } tệp.

linux.folders.cantreadone = không đọc được 1 tệp.

linux.folders.checkingfolder = đang kiểm tra thư mục này…

linux.folders.chooseatleastone = chọn ít nhất một loại để đưa vào.

linux.folders.choosefolder = chọn thư mục

linux.folders.cli = thư mục: { $state }

linux.folders.estdays = { $count ->
   *[other] { $display } ngày
}

linux.folders.estgloss = các tệp thay đổi trong vòng 5 phút dùng chung một đoạn. tệp chỉ có thông tin chi tiết không tốn lượt suy nghĩ.

linux.folders.estheading = khối lượng ước tính trong nhật ký của bạn

linux.folders.estoffline = không có ước tính khi nhật ký ngoại tuyến. bạn vẫn có thể xác nhận và các tệp sẽ chờ trên máy tính này.

linux.folders.estsegments = { $count ->
   *[other] ~{ $display } đoạn
}

linux.folders.estthoughts = { $count ->
   *[other] ~{ $display } lượt suy nghĩ
}

linux.folders.facetheading = khía cạnh (không bắt buộc)

linux.folders.facethelpactive = các đoạn mới từ thư mục này sẽ đi vào { $facet }.

linux.folders.facethelpnone = chọn khía cạnh để thêm vào mọi đoạn từ thư mục này.

linux.folders.facethelpsetup = mọi đoạn từ thư mục này sẽ đi vào { $facet }.

linux.folders.facetjournalupdate = cập nhật nhật ký của bạn để chọn khía cạnh.

linux.folders.facetnone = không có

linux.folders.facetoffline = không dùng được khía cạnh khi nhật ký ngoại tuyến.

linux.folders.facetunpaired = kết nối nhật ký để chọn khía cạnh.

linux.folders.fallbackmany = không thêm được nội dung của { $count } tệp nên chỉ đưa thông tin chi tiết vào.

linux.folders.fallbackone = không thêm được nội dung của 1 tệp nên chỉ đưa thông tin chi tiết vào.

linux.folders.finishsetup = hoàn tất thiết lập { $folder }.

linux.folders.intro = khi mục này đang bật, ứng dụng solstone nhận thay đổi từ các thư mục bạn chọn và thêm vào nhật ký của bạn theo từng đoạn năm phút.

linux.folders.journalupdate = đang chờ cập nhật nhật ký. thay đổi chờ trên máy tính này.

linux.folders.kind.documents = tài liệu

linux.folders.kind.documents.desc = PDF và tài liệu dài hơn. bản sửa đổi đi vào sau một giờ không lưu gì.

linux.folders.kind.notes = ghi chú

linux.folders.kind.notes.desc = ghi chú markdown và văn bản. thay đổi đi vào khi bạn chỉnh sửa.

linux.folders.kind.other = tệp khác (chỉ tên và thông tin chi tiết)

linux.folders.kind.other.desc = trình cài đặt, âm thanh, video và tệp khác. chỉ tên, kích thước và thông tin chi tiết của tệp đi vào, không bao giờ gồm nội dung tệp.

linux.folders.kind.photos = ảnh

linux.folders.kind.photos.desc = ảnh và hình ảnh khác.

linux.folders.kind.screenshots = ảnh chụp màn hình

linux.folders.kind.screenshots.desc = ảnh chụp màn hình lưu trong thư mục này.

linux.folders.kind.transcripts = bản chép lời

linux.folders.kind.transcripts.desc = phụ đề và bản chép lời đã lưu.

linux.folders.kindsgoingforward = thay đổi với các loại này áp dụng từ giờ về sau. những gì đã có trong nhật ký của bạn vẫn ở đó.

linux.folders.label = thư mục

linux.folders.many = { $count } thư mục

linux.folders.missing = { $folder } không còn trên máy tính này nữa.

linux.folders.mount.confirmaction = đọc từ ổ đĩa này

linux.folders.mount.confirmempty = thao tác này cho phép ứng dụng solstone đọc từ ổ đĩa đã gắn (có thể tải tệp về qua mạng) các tệp trong thư mục này có thể khớp với lựa chọn của bạn, rồi thêm các tệp khớp vào nhật ký của bạn. chỉ đọc các tệp có thể khớp với loại và khoảng thời gian bạn chọn, mỗi lần vài tệp. ứng dụng solstone gỡ từng bản sao tạm ngay khi tệp đã vào nhật ký, còn bản sao nào ổ đĩa tự lưu đệm sẽ ở lại cho đến khi ổ đĩa tự dọn.

linux.folders.mount.confirmsize = { $count ->
   *[other] thao tác này cho phép ứng dụng solstone đọc { $formatted } tệp (khoảng { $size }) từ ổ đĩa đã gắn này (có thể tải tệp về qua mạng), rồi thêm các tệp khớp vào nhật ký của bạn. chỉ đọc các tệp có thể khớp với loại và khoảng thời gian bạn chọn, mỗi lần vài tệp. ứng dụng solstone gỡ từng bản sao tạm ngay khi tệp đã vào nhật ký, còn bản sao nào ổ đĩa tự lưu đệm sẽ ở lại cho đến khi ổ đĩa tự dọn.
}

linux.folders.mount.confirmtitle = đọc tệp từ ổ đĩa đã gắn này?

linux.folders.mount.heading = tệp trên ổ đĩa đã gắn này

linux.folders.mount.holdbackoff = { $count ->
   *[other] { $formatted } tệp ({ $size }) đang chờ thử lại sau lỗi đọc.
}

linux.folders.mount.holdmetered = { $count ->
   *[other] { $formatted } tệp ({ $size }) đang chờ kết nối không giới hạn dữ liệu.
}

linux.folders.mount.holdpowersaver = { $count ->
   *[other] { $formatted } tệp ({ $size }) đang chờ tắt trình tiết kiệm pin.
}

linux.folders.mount.holdsleeping = { $count ->
   *[other] { $formatted } tệp ({ $size }) đang chờ máy tính này thức dậy.
}

linux.folders.mount.offnote = đọc tệp trên ổ đĩa đã gắn có thể tải tệp về qua mạng, nên ứng dụng solstone tạm chưa đọc tệp từ ổ đĩa này cho đến khi bạn bật.

linux.folders.mount.onnote = chỉ đọc các tệp có thể khớp với loại và khoảng thời gian bạn chọn, mỗi lần vài tệp. bản sao nào ổ đĩa tự lưu đệm sẽ ở lại cho đến khi ổ đĩa tự dọn.

linux.folders.mount.previewoff = { $count ->
   *[other] { $formatted } tệp ({ $size }) trên ổ đĩa đã gắn này chưa vào được vì chưa bật đọc từ ổ đĩa này.
}

linux.folders.mount.previewon = { $count ->
   *[other] gồm { $formatted } tệp ({ $size }) sẽ đọc từ ổ đĩa đã gắn này.
}

linux.folders.mount.reading = { $count ->
   *[other] đang đọc { $formatted } tệp ({ $size }) từ ổ đĩa đã gắn này.
}

linux.folders.mount.toggle = đọc tệp từ ổ đĩa đã gắn này

linux.folders.mount.waitingoff = { $count ->
   *[other] { $formatted } tệp ({ $size }) đang chờ vì chưa bật đọc từ ổ đĩa đã gắn này.
}

linux.folders.needattentionmany = { $count } thư mục cần bạn xem

linux.folders.norepeat = mục đã có trong nhật ký của bạn sẽ không được đưa vào lại.

linux.folders.nothinguntilconfirm = không có gì từ thư mục này đi vào cho đến khi bạn xác nhận.

linux.folders.off = thư mục này đang tắt. những gì đã có trong nhật ký của bạn vẫn ở đó.

linux.folders.oncount = { $count ->
   *[other] { $count } đang bật
}

linux.folders.oneintro = khi mục này đang bật, ứng dụng solstone nhận thay đổi từ { $folder } và thêm vào nhật ký của bạn theo từng đoạn năm phút.

linux.folders.openfolder = mở { $folder }

linux.folders.otheroff = chỉ loại tệp bạn chọn đi vào nhật ký của bạn. nếu một tệp quá lớn hoặc không đọc được, chỉ tên và thông tin chi tiết của tệp đi vào.

linux.folders.otheron = với các tệp ngoài loại bạn chọn, kể cả loại tệp không nhận ra được, chỉ tên và thông tin chi tiết đi vào nhật ký của bạn. các tệp thuộc loại bạn chọn nhưng quá lớn hoặc không đọc được cũng chỉ đi vào với tên và thông tin chi tiết.

linux.folders.overlapbody = các tệp ở cả hai nơi có thể đi vào nhật ký của bạn hai lần. bạn có thể chọn thư mục khác hoặc vẫn dùng thư mục này.

linux.folders.overlapchoose = chọn thư mục khác

linux.folders.overlapfact.folder = trùng với thư mục { $name } của bạn.

linux.folders.overlapfact.obsidian = trùng với vault Obsidian ({ $name }) của bạn.

linux.folders.overlapfact.screenshots = trùng với thư mục ảnh chụp màn hình ({ $name }) của bạn.

linux.folders.overlapheading.folder = thư mục này trùng với thư mục { $name } của bạn.

linux.folders.overlapheading.obsidian = thư mục này trùng với vault Obsidian ({ $name }) của bạn.

linux.folders.overlapheading.screenshots = thư mục này trùng với thư mục ảnh chụp màn hình ({ $name }) của bạn.

linux.folders.overlapoverride = vẫn dùng thư mục này

linux.folders.pageprogresscount = { $count ->
   *[other] { $done }/{ $total } mục trong nhật ký của bạn
}

linux.folders.pausedcomputer = thay đổi chờ trên máy tính này.

linux.folders.pausedcount = { $count ->
   *[other] { $count } đang tạm dừng
}

linux.folders.pausedfolder = bạn đã tạm dừng đồng bộ cho thư mục này. thay đổi chờ trên máy tính này cho đến khi bạn tiếp tục.

linux.folders.photos.chooseinjournal = chọn những gì đi vào

linux.folders.photos.chooseolderinjournal = chọn ảnh cũ hơn trong nhật ký của bạn

linux.folders.photos.exportgeneric = thư mục này trông giống bản xuất ảnh. mở nhật ký của bạn để xem chi tiết.

linux.folders.photos.exporttakeout = thư mục này trông giống bản xuất Google Takeout. mở nhật ký của bạn để xem chi tiết.

linux.folders.photos.futureonlynote = áp dụng cho ảnh mới thêm từ giờ về sau. ảnh cũ vẫn giữ nguyên trừ khi bạn quét để chọn trong nhật ký của bạn.

linux.folders.photos.heading = ảnh trong thư mục này

linux.folders.photos.interpretation = đây là loại thư mục nào

linux.folders.photos.interpretationnote = bộ sưu tập ảnh cá nhân cho phép nhật ký của bạn chọn từ các ảnh có ngày chụp trong thư mục này. thư mục hỗn hợp bỏ qua ảnh trừ khi có ngày chụp kèm đánh giá tích cực, chú thích hoặc từ khóa, hoặc bạn tự thêm trong nhật ký.

linux.folders.photos.keeporiginals = giữ tệp ảnh gốc

linux.folders.photos.keeporiginalsnote = mặc định chỉ bản sao nhỏ của ảnh được chọn đi vào nhật ký. bật mục này sẽ giữ tệp gốc (tối đa 64 MB với các định dạng được hỗ trợ) cho ảnh mới chọn từ giờ về sau. ảnh đã có trong nhật ký của bạn vẫn giữ nguyên.

linux.folders.photos.mixed = thư mục hỗn hợp

linux.folders.photos.openjournal = mở trong nhật ký của bạn

linux.folders.photos.personal = bộ sưu tập ảnh cá nhân

linux.folders.photos.scanolder = quét ảnh cũ hơn

linux.folders.photos.setupintro = ứng dụng solstone quét thông tin chi tiết của ảnh trước để nhật ký của bạn đếm được những gì đang có. ảnh mới phù hợp sẽ đi vào từ giờ về sau, còn ảnh cũ vẫn giữ nguyên cho đến khi bạn chọn lùi lại bao xa trong nhật ký.

linux.folders.photos.spanactivityonly = khoảng thời gian này áp dụng cho mọi thứ khác trong thư mục này. ảnh cũ vẫn giữ nguyên.

linux.folders.photos.status = { $count ->
   *[other] { $inJournal }/{ $selected } ảnh đã chọn trong nhật ký của bạn
}

linux.folders.photos.statuschoose = quét xong. mở nhật ký của bạn để xem số lượng và chọn những gì đi vào.

linux.folders.photos.statusinjournal = { $count ->
   *[other] { $display } ảnh trong nhật ký của bạn
}

linux.folders.photos.statusnewonlyolder = đang chờ ảnh mới. mở nhật ký của bạn để xem số lượng và chọn ảnh cũ hơn.

linux.folders.photos.statusnone = chưa chọn ảnh nào.

linux.folders.photos.statusolderscanned = đã quét ảnh cũ hơn. mở nhật ký của bạn để xem số lượng và chọn lùi lại bao xa.

linux.folders.photos.statusoriginals = { $count ->
   *[other] đã chọn { $display } tệp gốc
}

linux.folders.photos.statuspaused = đã tạm dừng chọn ảnh. không có ảnh nào đi vào.

linux.folders.photos.statusscanning = đang quét thông tin chi tiết ảnh… chưa có ảnh nào đi vào trong lúc quét.

linux.folders.photos.statusscanpaused = đã tạm dừng quét ảnh. tiếp tục để quét xong thông tin chi tiết.

linux.folders.photos.statusundated = { $count ->
   *[other] { $display } ảnh không có ngày chụp. xem lại trong nhật ký của bạn.
}

linux.folders.photos.statuswaitingnew = đang chờ ảnh mới.

linux.folders.photos.unavailablecount = { $count ->
   *[other] { $display } ảnh không có sẵn
}

linux.folders.photos.useselection = chọn ảnh cùng nhật ký của bạn

linux.folders.photos.useselectionoff = ảnh hiện có vẫn giữ nguyên. bật mục này chỉ áp dụng cho ảnh mới thêm từ giờ về sau.

linux.folders.photos.useselectionon = ứng dụng solstone đọc thông tin chi tiết của ảnh để nhật ký của bạn chọn ảnh nào cần đưa vào trước khi ứng dụng đọc toàn bộ tệp.

linux.folders.photos.waitingdevice = { $count ->
   *[other] { $display } ảnh đang chờ trên máy tính này
}

linux.folders.preview = xem trước

linux.folders.previewcontentcount = { $count ->
   *[other] { $display } tệp có nội dung ({ $size })
}

linux.folders.previewfailed = không đọc được thư mục này để đếm nội dung bên trong.

linux.folders.previewmetacount = { $count ->
   *[other] { $display } tệp khác (chỉ thông tin chi tiết)
}

linux.folders.previewspancount = { $count ->
   *[other] { $display } mục · { $start } đến { $end }
}

linux.folders.previewzero = chưa chọn mục hiện có nào

linux.folders.refused = ứng dụng solstone không mở được thư mục này. chọn thư mục khác.

linux.folders.remove = gỡ thư mục

linux.folders.removebody = sẽ không còn gì từ thư mục này đi vào nhật ký của bạn nữa. những gì đã có trong nhật ký của bạn vẫn ở đó, và không có gì trong { $folder } thay đổi.

linux.folders.removeheading = gỡ { $folder } khỏi ứng dụng solstone?

linux.folders.scopenote = gồm cả thư mục con. tệp đang tải dở sẽ chờ cho đến khi xong; tệp ẩn được bỏ qua.

linux.folders.software.confirmaction = đưa vào

linux.folders.software.confirmbody = mọi thứ bên trong gói phần mềm khớp với loại và khoảng thời gian bạn chọn sẽ đi vào nhật ký của bạn. có thể lên tới hàng nghìn tệp, và vẫn ở đó nếu sau này bạn tắt mục này.

linux.folders.software.confirmtitle = đưa gói phần mềm vào?

linux.folders.software.heading = gói phần mềm

linux.folders.software.leftout = các gói phần mềm không đưa vào

linux.folders.software.offnote = bộ công cụ, thư viện mã nguồn và kết quả dựng thường không phải công việc của chính bạn nên được bỏ qua trừ khi bạn bật mục này.

linux.folders.software.onnote = bộ công cụ, thư viện mã nguồn và kết quả dựng cũng sẽ đi vào, nhưng chỉ những gì khớp với loại và khoảng thời gian bạn chọn.

linux.folders.software.showall = hiện tất cả { $count }

linux.folders.software.staysnote = những gì đã có trong nhật ký của bạn vẫn ở đó.

linux.folders.software.toggle = đưa gói phần mềm vào

linux.folders.startfromtoday = bắt đầu từ hôm nay

linux.folders.stays = những gì đã có trong nhật ký của bạn vẫn ở đó nếu bạn xóa tệp khỏi thư mục, tạm dừng hoặc tắt mục này.

linux.folders.tileprogresscount = { $count ->
   *[other] { $folder } · { $display }/{ $total } trong nhật ký của bạn
}

linux.folders.two = { $first }, { $second }

linux.folders.unmounted = { $folder } hiện chưa được gắn.

linux.folders.unpaired = thay đổi chờ trên máy tính này cho đến khi bạn kết nối nhật ký.

linux.folders.unreadable = không đọc được { $folder }.

linux.folders.waiting = { $count } đang chờ đồng bộ

linux.folders.whatcomesin = những gì đi vào

linux.glow.close.a11y = đóng glow

linux.glow.editor.placeholder.a11y = suy nghĩ đã gõ

linux.glow.guide.desktop.body = ở chế độ giọng nói, micrô của bạn đang bật và những gì bạn chia sẻ sẽ đi thẳng vào nhật ký của bạn. glow cũng dạy nhật ký nhận giọng nói của chính bạn.

linux.glow.guide.desktop.cta = đã hiểu

linux.glow.guide.desktop.title = cách glow hoạt động

linux.glow.guide.footer.desktop = khi gõ, micrô sẽ tự tắt tiếng. chuyển sang cửa sổ khác, thu nhỏ hoặc khóa màn hình cũng sẽ kết thúc glow.

linux.glow.guide.motion.pause.a11y = tạm dừng hiệu ứng chuyển động

linux.glow.guide.motion.play.a11y = phát hiệu ứng chuyển động

linux.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W hoặc di chuột lên × ở góc trên bên phải

linux.glow.guide.tile.finish.title = hoàn tất

linux.glow.guide.tile.open.caption.linux = Ctrl+G trong ứng dụng · khay hệ thống hoặc cài đặt glow

linux.glow.guide.tile.open.title = mở glow

linux.glow.guide.tile.type.caption.desktop = nhấp vào giữa hoặc bắt đầu gõ

linux.glow.guide.tile.type.title = gõ thay vì nói

linux.glow.guide.tile.voice.caption.winlinux = nhấp vào cạnh hoặc nhấn Ctrl+Shift+M

linux.glow.guide.tile.voice.title = quay lại giọng nói

linux.glow.home.action.hint.desktop = mở không gian riêng tư để nói hoặc gõ vào nhật ký của bạn

linux.glow.menu.item = mở glow

linux.glow.mode.type.a11y = chuyển sang gõ

linux.glow.mode.voice.a11y = chuyển sang giọng nói

linux.glow.name = glow

linux.glow.settings.guide.button = xem cách glow hoạt động

linux.glow.settings.inputs.heading = đầu vào

linux.glow.settings.mic.default = mặc định của hệ thống

linux.glow.settings.mic.label = micrô

linux.glow.settings.mic.listfailed = không liệt kê được micrô

linux.glow.settings.mic.none = không tìm thấy micrô

linux.glow.settings.mic.selectedmissing = { $name } chưa kết nối

linux.glow.settings.savefailed = không lưu được cài đặt glow. thử lại sau một lát.

linux.glow.settings.scene.garden = khu vườn

linux.glow.settings.scene.heading = cảnh nền

linux.glow.settings.scene.stars = bầu trời sao

linux.glow.settings.sensitivity.heading = độ nhạy giọng nói

linux.glow.settings.sensitivity.help = mức độ cảnh nền phản ứng với giọng nói nhỏ.

linux.glow.settings.sensitivity.reset = đặt lại về 3x

linux.glow.state.cantopenhere = glow chưa mở được trên máy tính này. xem cách sửa

linux.glow.state.miclost = micrô đã ngắt kết nối · đã chuyển sang gõ

linux.glow.state.micmissing = không tìm thấy micrô · chỉ gõ

linux.glow.state.micselectedmissing = micrô đã chọn chưa kết nối · chỉ gõ

linux.glow.state.micunavailable = micrô không có sẵn · chỉ gõ

linux.glow.state.nolock = không mở được glow: không kiểm tra được trạng thái khóa màn hình. xem chi tiết

linux.glow.state.nolock.details = chi tiết cho hỗ trợ:

linux.glow.state.nolock.explain = glow chỉ mở khi ứng dụng biết được màn hình có đang khóa không, để tự đóng khi bạn khóa màn hình. ứng dụng không kiểm tra được điều đó trên máy tính này. xem trợ giúp tại { $url }.

linux.glow.state.nolock.notice = không mở được glow vì ứng dụng không biết được khi nào màn hình của bạn đang khóa. mở ứng dụng solstone rồi chọn glow để xem chi tiết.

linux.glow.state.notready = glow chưa sẵn sàng trên thiết bị này. glow vẫn cần hoàn tất thiết lập từ nhật ký của bạn.

linux.glow.state.notready.retry = thử lại

linux.glow.state.openfailed = lúc này không mở được glow. thử lại sau một lát.

linux.glow.state.savefailed.generic = không lưu được một glow trên thiết bị này. thử lại sau một lát.

linux.glow.state.savefailed.storagefull = không lưu được một glow vì dung lượng lưu trữ đã đầy. giải phóng dung lượng trên thiết bị này rồi thử lại.

linux.glow.state.sendconflict = không thêm được một glow vào nhật ký của bạn và glow vẫn ở trên thiết bị này.

linux.home.addmoresub = máy tính này, nhật ký của bạn, bản nhập

linux.home.allpausedcount = { $count ->
   *[other] đã tạm dừng ({ $display })
}

linux.home.allrunningcount = { $count ->
   *[other] đang chạy trong nền ({ $display })
}

linux.home.discoverynotnow = để sau

linux.home.discoveryobsidianheading = tìm thấy trên máy tính này: Obsidian

linux.home.discoveryobsidianmany = { $count ->
   *[other] có { $display } vault. chọn một vault để đưa ghi chú vào nhật ký của bạn.
}

linux.home.discoveryobsidianone = thiết lập Obsidian để đưa ghi chú từ { $vault } vào nhật ký của bạn.

linux.home.discoveryturnon = thiết lập

linux.home.pausedcount = { $count ->
   *[other] { $display } đã tạm dừng
}

linux.home.runningcount = { $count ->
   *[other] { $display } đang chạy trong nền
}

linux.home.runningpausedpair = { $running }, { $paused }

linux.home.screenlockunseen = ứng dụng không biết được khi nào màn hình của bạn đang khóa, nên khóa màn hình sẽ không dừng việc tiếp nhận màn hình, hoạt động trên máy tính hoặc trình duyệt.

linux.home.tile.a11y.hint = mở ô này

linux.home.tile.a11y.kind = ô

linux.home.tile.a11y.moved = đã chuyển đến vị trí { $position }/{ $count }

linux.home.tile.menu.earlier = chuyển lên trước

linux.home.tile.menu.later = chuyển xuống sau

linux.home.tile.menu.unpin = gỡ khỏi trang chính

linux.home.tile.offline = mở khi có kết nối

linux.home.tile.origin.agent = do { $agent } tạo

linux.home.tile.origin.file = thêm từ tệp

linux.home.tile.origin.record = từ @{ $handle }

linux.home.tile.origin.record.nohandle = ô công khai

linux.import.allhistory = toàn bộ lịch sử nhập trong nhật ký của bạn

linux.import.attention = cần bạn xem

linux.import.cancel.a11y = hủy { $name }

linux.import.cannotconvert = thiết bị này không chuyển đổi được ảnh này

linux.import.checkingdetail = đang kiểm tra toàn bộ tệp

linux.import.checkingfile = đang kiểm tra tệp

linux.import.delivered = đã đến nhật ký của bạn

linux.import.discovery.a11ydismiss = bỏ qua { $name }

linux.import.discovery.a11yimport = nhập { $name }

linux.import.discovery.a11yimportblogger = nhập Blogger từ { $name }

linux.import.discovery.a11yimportkeep = nhập Google Keep từ { $name }

linux.import.discovery.a11yimportkeepblogger = nhập Google Keep và Blogger từ { $name }

linux.import.discovery.a11yrecover = hiện lại { $name }

linux.import.discovery.a11yreveal = hiện { $name } trong Tập tin

linux.import.discovery.actioncancel = hủy

linux.import.discovery.actioncheckagain = kiểm tra lại

linux.import.discovery.actioncheckanother = kiểm tra thư mục khác…

linux.import.discovery.actioncheckdefault = kiểm tra { $folder }

linux.import.discovery.actionchecknow = kiểm tra ngay

linux.import.discovery.actionchooseanother = chọn thư mục khác…

linux.import.discovery.actionchoosefolder = chọn thư mục…

linux.import.discovery.actionchooselocal = chọn thư mục trên máy…

linux.import.discovery.actionclose = đóng kết quả

linux.import.discovery.actiondismiss = bỏ qua

linux.import.discovery.actionimport = nhập…

linux.import.discovery.actionimportblogger = nhập Blogger…

linux.import.discovery.actionimportkeep = nhập Google Keep…

linux.import.discovery.actionimportkeepblogger = nhập Google Keep và Blogger…

linux.import.discovery.actionreveal = hiện trong Tập tin

linux.import.discovery.actionshowagain = hiện lại

linux.import.discovery.actionswitchrepeat = chuyển kiểm tra định kỳ sang { $folder }

linux.import.discovery.actiontryagain = thử lại

linux.import.discovery.actionturnoff = tắt

linux.import.discovery.alldismissed = mọi đề xuất từ lần kiểm tra này đã được bỏ qua.

linux.import.discovery.cancelled = đã hủy kiểm tra.

linux.import.discovery.checkedheader = đã kiểm tra { $folder } · { $when }

linux.import.discovery.checkingdetail = đang đọc tên tệp và danh sách tệp trong các tệp ZIP trên máy.

linux.import.discovery.checkingfolder = đang kiểm tra { $folder }…

linux.import.discovery.confirmbtnentire = nhập toàn bộ tệp

linux.import.discovery.confirmbtnfile = nhập tệp

linux.import.discovery.confirmbtnleave = để lại đây

linux.import.discovery.confirmbtnsendentire = gửi toàn bộ tệp

linux.import.discovery.confirmdestination = đích

linux.import.discovery.confirmhealthsized = toàn bộ tệp { $size } sẽ đi vào nhật ký của bạn để xử lý nhập. nhật ký giữ tệp một giờ để bạn xem trước và xác nhận trước khi thêm bất cứ gì, và tự động gỡ bản đã tải lên khi xong.

linux.import.discovery.confirmhealthunsized = toàn bộ tệp sẽ đi vào nhật ký của bạn để xử lý nhập. nhật ký giữ tệp một giờ để bạn xem trước và xác nhận trước khi thêm bất cứ gì, và tự động gỡ bản đã tải lên khi xong.

linux.import.discovery.confirmmixedbloggersized = toàn bộ tệp { $size } sẽ đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Blogger vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmmixedbloggerunsized = toàn bộ tệp sẽ đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Blogger vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmmixedgeminisized = toàn bộ tệp { $size } sẽ đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa hoạt động Gemini vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong, trừ khi đã bật giữ bản gốc cho Gemini trong nhật ký.

linux.import.discovery.confirmmixedgeminiunsized = toàn bộ tệp sẽ đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa hoạt động Gemini vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong, trừ khi đã bật giữ bản gốc cho Gemini trong nhật ký.

linux.import.discovery.confirmmixedkeepbloggersized = toàn bộ tệp { $size } sẽ đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Google Keep và Blogger vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmmixedkeepbloggerunsized = toàn bộ tệp sẽ đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Google Keep và Blogger vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmmixedkeepsized = toàn bộ tệp { $size } sẽ đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Google Keep vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmmixedkeepunsized = toàn bộ tệp sẽ đi vào nhật ký của bạn để xử lý nhập, dù bản nhập này chỉ đưa Google Keep vào. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmregularautoremovesized = tệp { $size } này sẽ đi vào nhật ký của bạn để xử lý nhập. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmregularautoremoveunsized = tệp này sẽ đi vào nhật ký của bạn để xử lý nhập. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmregularkeepablesized = tệp { $size } này sẽ đi vào nhật ký của bạn để xử lý nhập. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong, trừ khi đã bật giữ bản gốc cho định dạng này trong nhật ký.

linux.import.discovery.confirmregularkeepableunsized = tệp này sẽ đi vào nhật ký của bạn để xử lý nhập. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong, trừ khi đã bật giữ bản gốc cho định dạng này trong nhật ký.

linux.import.discovery.confirmwithphotosbloggersized = toàn bộ tệp { $size } đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Blogger vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmwithphotosbloggerunsized = toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Blogger vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmwithphotoskeepbloggersized = toàn bộ tệp { $size } đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep và Blogger vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmwithphotoskeepbloggerunsized = toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep và Blogger vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmwithphotoskeepsized = toàn bộ tệp { $size } đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.confirmwithphotoskeepunsized = toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep vào, không bao giờ là Google Photos. nhật ký kiểm tra tệp và tự động gỡ bản đã tải lên khi nhập xong.

linux.import.discovery.defermark = xác nhận dấu nhận biết của nhật ký trước khi kiểm tra bản xuất. bạn vẫn có thể chọn tệp thủ công.

linux.import.discovery.deferoffline = hiện không kết nối được tới nhật ký của bạn nên ứng dụng không xác nhận được định dạng bản xuất nào được hỗ trợ. chọn tệp thủ công, hoặc thử lại khi đã kết nối.

linux.import.discovery.deferunpaired = kết nối nhật ký để tìm bản xuất tại đây. nhật ký sẽ cho ứng dụng biết định dạng nào được hỗ trợ. bạn vẫn có thể chọn tệp thủ công.

linux.import.discovery.deferunsupported = cập nhật nhật ký của bạn để tìm bản xuất được hỗ trợ tại đây. bạn vẫn có thể chọn tệp thủ công.

linux.import.discovery.detailsb1 = chỉ xem các tệp trực tiếp trong thư mục bạn chọn và danh sách tệp trong các tệp ZIP trên máy tại đó.

linux.import.discovery.detailsb2 = không bao giờ đọc nội dung bên trong, giải nén tệp nén hay gửi tên tệp, đường dẫn hoặc kết quả khớp ra khỏi máy tính này.

linux.import.discovery.detailsb3 = bỏ qua tệp giữ chỗ chỉ có trên đám mây, tệp đang tải xuống, tệp ẩn, liên kết và tệp nén bị mã hóa hoặc không đọc được.

linux.import.discovery.detailsb4 = tách riêng khỏi các thư mục đang đồng bộ của bạn; tắt kiểm tra không ảnh hưởng đến những thư mục đó.

linux.import.discovery.detailstoggle = những gì được xem khi kiểm tra

linux.import.discovery.dismissedtoggle = đã bỏ qua ({ $count })

linux.import.discovery.emptyclean = không tìm thấy bản xuất được hỗ trợ nào trong { $folder }.

linux.import.discovery.emptypartial = không tìm thấy bản xuất được hỗ trợ nào trong { $folder }, nhưng một số mục không kiểm tra được.

linux.import.discovery.heading = tìm bản xuất

linux.import.discovery.issueaccess = ứng dụng solstone không mở được mục này. kiểm tra quyền thư mục hoặc chọn thư mục khác.

linux.import.discovery.issuechanged = mục này đã thay đổi từ lần kiểm tra trước. xem thông tin chi tiết mới rồi chọn lại.

linux.import.discovery.issuefailed = không chuẩn bị được mục này để nhập. kiểm tra lại rồi thử lần nữa.

linux.import.discovery.issuegone = mục đó không còn trong { $folder } nữa. kiểm tra lại để làm mới danh sách.

linux.import.discovery.issueunavailable = không xác nhận được nhật ký của bạn cho bản nhập này. kiểm tra kết nối nhật ký rồi thử lại.

linux.import.discovery.kindblogger = có thể là bản xuất Blogger

linux.import.discovery.kindchat = có thể là bản xuất trò chuyện

linux.import.discovery.kindenex = có thể là bản xuất Evernote

linux.import.discovery.kindgemini = có thể là bản xuất hoạt động Gemini

linux.import.discovery.kindhealth = có thể là bản xuất Apple Health

linux.import.discovery.kindjournal = có thể là bản xuất ứng dụng Nhật ký của Apple

linux.import.discovery.kindkeep = có thể là bản xuất Google Keep

linux.import.discovery.kindkeepblogger = có thể là bản xuất Google Keep và Blogger

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = ZIP hỗn hợp · chọn mục này sẽ đưa toàn bộ tệp tới nhật ký của bạn để xử lý nhập; nhật ký gỡ bản đã tải lên khi xong trừ khi đã bật giữ bản gốc cho Gemini.

linux.import.discovery.mixedcaveatphotosdualblogger = quét ảnh chạy tại chỗ không cần sao chép toàn bộ tệp, và chỉ ảnh đáng nhớ đi vào. để nhập Blogger, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos, và chỉ Blogger đi vào.

linux.import.discovery.mixedcaveatphotosdualkeep = quét ảnh chạy tại chỗ không cần sao chép toàn bộ tệp, và chỉ ảnh đáng nhớ đi vào. để nhập Google Keep, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos, và chỉ Google Keep đi vào.

linux.import.discovery.mixedcaveatphotosdualkeepblogger = quét ảnh chạy tại chỗ không cần sao chép toàn bộ tệp, và chỉ ảnh đáng nhớ đi vào. để nhập Google Keep và Blogger, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos, và chỉ Google Keep và Blogger đi vào.

linux.import.discovery.mixedcaveatphotosnotesblogger = ZIP hỗn hợp · nếu chọn mục này, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Blogger vào, không bao giờ là Google Photos, và nhật ký gỡ bản đã tải lên khi xong.

linux.import.discovery.mixedcaveatphotosnoteskeep = ZIP hỗn hợp · nếu chọn mục này, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep vào, không bao giờ là Google Photos, và nhật ký gỡ bản đã tải lên khi xong.

linux.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP hỗn hợp · nếu chọn mục này, toàn bộ tệp đi tới nhật ký của bạn để xử lý nhập, gồm cả Google Photos. bản nhập này chỉ đưa Google Keep và Blogger vào, không bao giờ là Google Photos, và nhật ký gỡ bản đã tải lên khi xong.

linux.import.discovery.mixedcaveattakeout = ZIP hỗn hợp · chọn mục này sẽ đưa toàn bộ tệp tới nhật ký của bạn để xử lý nhập; nhật ký gỡ bản đã tải lên khi xong.

linux.import.discovery.onetimeaccess = ứng dụng solstone không mở được { $folder }. kiểm tra quyền thư mục hoặc chọn thư mục khác.

linux.import.discovery.onetimecloudbody = thử thư mục khác trên máy tính này, hoặc tự chọn tệp bản xuất.

linux.import.discovery.onetimecloudheadline = ứng dụng solstone không kiểm tra được { $folder }

linux.import.discovery.otherheader = kiểm tra một lần · { $folder }

linux.import.discovery.othersubnote = kiểm tra định kỳ vẫn giữ trên { $repeatfolder }.

linux.import.discovery.overlaponetime = thư mục { $folder } cũng đang đồng bộ trong mục thư mục. kiểm tra bản xuất tại đây tách riêng và không ảnh hưởng đến việc đồng bộ trong mục thư mục.

linux.import.discovery.overlaprepeat = thư mục { $folder } cũng đang đồng bộ trong mục thư mục. kiểm tra bản xuất tại đây tách riêng; tắt mục này vẫn giữ nguyên việc đồng bộ trong mục thư mục.

linux.import.discovery.oversizechip = quá lớn

linux.import.discovery.oversizedetailsized = { $size } · tệp này lớn hơn mức giới hạn nhập { $limit }. nếu dịch vụ có bản xuất nhỏ hơn, hãy yêu cầu bản đó.

linux.import.discovery.oversizedetailunsized = tệp này lớn hơn mức giới hạn nhập { $limit }. nếu dịch vụ có bản xuất nhỏ hơn, hãy yêu cầu bản đó.

linux.import.discovery.pausedaccessbody = các đề xuất trước đó đã được ẩn. khôi phục quyền truy cập hoặc chọn thư mục khác để tiếp tục kiểm tra.

linux.import.discovery.pausedaccessheadline = đã tạm dừng kiểm tra · ứng dụng solstone không truy cập được { $folder }

linux.import.discovery.pausedcloudbody = thử thư mục khác trên máy tính này, hoặc tự chọn tệp bản xuất từ { $folder }.

linux.import.discovery.pausedcloudheadline = đã tạm dừng kiểm tra · ứng dụng solstone không kiểm tra được { $folder }

linux.import.discovery.reasonblogger = danh sách ZIP khớp với bản xuất Blogger.

linux.import.discovery.reasonchat = danh sách ZIP có conversations.json. nhật ký của bạn sẽ tự nhận ra đó là ChatGPT hay Claude.

linux.import.discovery.reasonenex = tệp .enex.

linux.import.discovery.reasongemini = danh sách ZIP khớp với bản xuất hoạt động Gemini.

linux.import.discovery.reasonhealth = danh sách ZIP khớp với bản xuất Apple Health.

linux.import.discovery.reasonjournalfolder = thư mục khớp với bố cục bản xuất ứng dụng Nhật ký của Apple.

linux.import.discovery.reasonjournalzip = danh sách ZIP khớp với bản xuất ứng dụng Nhật ký của Apple.

linux.import.discovery.reasonkeep = danh sách ZIP khớp với bản xuất Google Keep.

linux.import.discovery.reasonkeepblogger = danh sách ZIP khớp với Google Keep và Blogger.

linux.import.discovery.reasonmixedblogger = danh sách ZIP khớp với Blogger cùng các tệp khác.

linux.import.discovery.reasonmixedgemini = danh sách ZIP khớp với hoạt động Gemini cùng các tệp khác.

linux.import.discovery.reasonmixedkeep = danh sách ZIP khớp với Google Keep cùng các tệp khác.

linux.import.discovery.reasonmixedkeepblogger = danh sách ZIP khớp với Google Keep và Blogger cùng các tệp khác.

linux.import.discovery.reasonphotosblogger = danh sách ZIP khớp với Google Photos và Blogger.

linux.import.discovery.reasonphotoskeep = danh sách ZIP khớp với Google Photos và Google Keep.

linux.import.discovery.reasonphotoskeepblogger = danh sách ZIP khớp với Google Photos, Google Keep và Blogger.

linux.import.discovery.repeatactiveidle = đang tự động kiểm tra { $folder }

linux.import.discovery.repeatmeta = kiểm tra lần cuối { $when }

linux.import.discovery.repeatmetapartial = kiểm tra lần cuối { $when } · đã bỏ qua một số mục

linux.import.discovery.repeatoptinempty = nếu bạn đã yêu cầu một bản xuất nhưng chưa có, ứng dụng solstone có thể kiểm tra lại { $folder } khi khởi động, khi máy tính này thức dậy, khi bạn mở mục nhập và khoảng mỗi 15 phút trong lúc ứng dụng đang chạy. các lần kiểm tra định kỳ cũng xem danh sách tệp bên trong tệp ZIP trên máy tại đây và hiện số lượng trong mục nhập khi có bản xuất mới.

linux.import.discovery.repeatoptinenable = tiếp tục kiểm tra { $folder }

linux.import.discovery.repeatoptinheading = tiếp tục kiểm tra { $folder }?

linux.import.discovery.repeatoptinmatches = ứng dụng solstone có thể kiểm tra lại { $folder } khi khởi động, khi máy tính này thức dậy, khi bạn mở mục nhập và khoảng mỗi 15 phút trong lúc ứng dụng đang chạy. các lần kiểm tra định kỳ cũng xem danh sách tệp bên trong tệp ZIP trên máy tại đây. kết quả từ lần kiểm tra này vẫn giữ nguyên; chỉ các bản xuất mới xuất hiện sau mới hiện số lượng trong mục nhập.

linux.import.discovery.repeatoptinnotnow = để sau

linux.import.discovery.scopedefault = kiểm tra { $folder } để tìm bản xuất mà nhật ký của bạn có thể nhập. việc kiểm tra đọc tên tệp và danh sách tệp bên trong các tệp ZIP trên máy tại đó, kể cả các tệp ZIP không liên quan; nội dung bên trong vẫn đóng, và không có gì đi vào nhật ký của bạn cho đến khi bạn chọn một mục.

linux.import.discovery.scopemanual = chọn một thư mục trên máy để tìm bản xuất mà nhật ký của bạn có thể nhập. việc kiểm tra đọc tên tệp và danh sách tệp bên trong các tệp ZIP trên máy tại đó, kể cả các tệp ZIP không liên quan; nội dung bên trong vẫn đóng, và không có gì đi vào nhật ký của bạn cho đến khi bạn chọn một mục.

linux.import.discovery.skippedbody = ứng dụng solstone bỏ qua tệp giữ chỗ trên đám mây để không tự tải xuống, cùng các tệp đang tải xuống, liên kết, mục ẩn, tệp ZIP bị mã hóa hoặc không đọc được, tệp nén vượt giới hạn danh sách và các mục còn lại nếu thư mục rất lớn chạm giới hạn kiểm tra.

linux.import.discovery.skippedcounted = { $count ->
   *[other] đã bỏ qua { $count } mục trong { $folder } không kiểm tra được.
}

linux.import.discovery.skippedlimit = một số mục trong { $folder } không kiểm tra được.

linux.import.discovery.skippedtoggle = vì sao một số mục bị bỏ qua

linux.import.discovery.splitgap = { $count ->
   *[other] thiếu phần { $missing } và chưa rõ tổng số phần. ứng dụng solstone không tự gộp các phần lại.
}

linux.import.discovery.splitguidance = để nhập gọn, hãy yêu cầu một bản xuất Google Takeout nhỏ hơn chỉ gồm sản phẩm bạn muốn.

linux.import.discovery.splitheading = { $count ->
   *[other] có thể là bản xuất chia nhiều phần · tìm thấy { $count } phần
}

linux.import.discovery.splitunknown = { $count ->
   *[other] chỉ có phần { $parts } và chưa rõ tổng số phần. ứng dụng solstone không tự gộp các phần lại.
}

linux.import.discovery.stopped = đã dừng kiểm tra { $folder } và xóa các đề xuất cùng mục đã bỏ qua đã lưu. các bản nhập bạn đã chọn không bị ảnh hưởng.

linux.import.discovery.switchbody = sẽ dừng kiểm tra { $oldfolder } và xóa các mục đã bỏ qua đã lưu. các bản nhập bạn đã chọn không bị ảnh hưởng.

linux.import.discovery.switchconfirm = đổi thư mục

linux.import.discovery.switchheading = chuyển kiểm tra định kỳ sang { $newfolder }?

linux.import.discovery.switchkeep = giữ { $oldfolder }

linux.import.discovery.xdghome = chưa đặt thư mục Downloads riêng trên máy tính này. ứng dụng solstone sẽ không kiểm tra toàn bộ thư mục chính của bạn; hãy chọn một thư mục cụ thể.

linux.import.expired = đã hết hạn

linux.import.explanation = thêm mọi tệp bạn chọn tại đây hoặc thả vào cửa sổ này. nhật ký của bạn sẽ tự nhận ra đó là loại tệp gì.

linux.import.explanationnodrop = thêm mọi tệp bạn chọn tại đây. nhật ký của bạn sẽ tự nhận ra đó là loại tệp gì.

linux.import.filecount = { $count ->
   *[other] { $count } tệp
}

linux.import.filekind = nhật ký của bạn không nhận loại tệp này

linux.import.filemissing = bản sao trên thiết bị này không còn

linux.import.filenotread = không đọc được mục này. hãy thêm lại

linux.import.filetoolarge = tệp lớn hơn mức nhật ký của bạn nhận

linux.import.fileunreadable = không đọc được bản sao trên thiết bị này nữa. gỡ bản sao rồi chọn lại tệp.

linux.import.held = hiện chưa gửi tới nhật ký của bạn. từng mục có ghi lý do.

linux.import.integritymismatch = tệp không còn nguyên vẹn khi đến nơi. thử gửi lại.

linux.import.inyourjournalrel = đã đến nhật ký của bạn · { $when }

linux.import.journalrefusal = nhật ký của bạn không chấp nhận được mục này.

linux.import.moreimports = thêm bản nhập

linux.import.moreimportssub = hướng dẫn, tùy chọn và lịch sử nhập trong nhật ký của bạn

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = thiết bị này không còn đủ dung lượng

linux.import.nospacejournal = hiện không đủ chỗ cho tệp { $total } này. giải phóng dung lượng nơi đặt nhật ký của bạn hoặc hủy các bản nhập chưa xong, rồi thử lại.

linux.import.nothingwassaved = chưa có gì được lưu trên thiết bị này.

linux.import.nothingyet = chưa có gì.

linux.import.pairagain = nhật ký của bạn ngừng chấp nhận thiết bị này. bản nhập chờ ở đây cho đến khi bạn ghép nối lại.

linux.import.paused = đã tạm dừng

linux.import.pauseddetail = đã tạm dừng ở { $sent }/{ $total }. sẽ tiếp tục từ đây khi nhật ký của bạn sẵn sàng.

linux.import.progressof = { $sent }/{ $total }

linux.import.progresspercent = { $sent }/{ $total } ({ $percent }%)

linux.import.progressqueued = { $count ->
   *[other] { $sent }/{ $total } · còn { $count } mục đang chờ
}

linux.import.readyinjournalcount = { $count ->
   *[other] { $count } sẵn sàng trong nhật ký của bạn
}

linux.import.readytoreview = sẵn sàng để xem lại

linux.import.recent.arrived.plain.a11y = { $name }, đã đến nhật ký của bạn, { $when }.

linux.import.recent.complete = đã nhập xong

linux.import.recent.complete.a11y = { $name }, đã nhập xong, { $when }. mở trong nhật ký của bạn.

linux.import.recent.complete.plain.a11y = { $name }, đã nhập xong, { $when }.

linux.import.recent.complete.rel = đã nhập xong · { $when }

linux.import.recent.failed = không nhập được

linux.import.recent.failed.a11y = { $name }, không nhập được, { $when }. mở trong nhật ký của bạn.

linux.import.recent.failed.plain.a11y = { $name }, không nhập được, { $when }.

linux.import.recent.failed.rel = không nhập được · { $when }

linux.import.recentrow.a11y = { $name }, đã đến nhật ký của bạn, { $when }. mở trong nhật ký của bạn.

linux.import.remove.a11y = gỡ { $name }

linux.import.removeerror = không gỡ được mục này. thử lại.

linux.import.removereadytoreview = thao tác này gỡ bản sao trên thiết bị này. bản đang chờ trong nhật ký của bạn vẫn ở đó cho đến khi bạn bỏ hoặc hết hạn.

linux.import.resumingfrom = đang tiếp tục từ { $sent }/{ $total }

linux.import.reviewcount = { $count ->
   *[other] { $count } sẵn sàng để xem lại
}

linux.import.reviewdetail = đã lưu trong nhật ký của bạn. xem trước và xác nhận để bắt đầu.

linux.import.reviewdetailhour = đã lưu trong nhật ký của bạn. xem lại trong một giờ trước khi nhật ký gỡ bản đang chờ.

linux.import.reviewexpireddetail = bản đang chờ trong nhật ký của bạn đã hết hạn. thiết bị này vẫn giữ tệp.

linux.import.reviewinjournal = xem lại trong nhật ký của bạn

linux.import.reviewinjournal.a11y = xem lại { $name } trong nhật ký của bạn

linux.import.saved = đã lưu trên thiết bị này: { $count }

linux.import.saving = đang lưu trên thiết bị này: { $saved }/{ $total }

linux.import.sendagain = gửi lại để xem lại

linux.import.sendagain.a11y = gửi lại { $name } để xem lại

linux.import.sending = đang gửi

linux.import.sendingellipsis = đang gửi tới nhật ký của bạn…

linux.import.sendingtojournal = đang gửi tới nhật ký của bạn.

linux.import.sizebytes = { $size } B

linux.import.sizegb = { $size } GB

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.stageddays = { $count ->
   *[other] { $display } ngày sẵn sàng để xem lại trong nhật ký của bạn.
}

linux.import.stagedfallback = sẵn sàng để xem lại trong nhật ký của bạn.

linux.import.stagedfile = { $file } sẵn sàng để xem lại trong nhật ký của bạn.

linux.import.stagedthoughts = { $count ->
   *[other] { $display } lượt suy nghĩ sẵn sàng để xem lại trong nhật ký của bạn.
}

linux.import.stagedthoughtsdays = { $thoughts ->
   *[other] { $thoughtsDisplay } lượt suy nghĩ qua { $days ->
       *[other] { $daysDisplay } ngày
    } sẵn sàng để xem lại trong nhật ký của bạn.
}

linux.import.statusneedsyou = bản nhập cần bạn xem

linux.import.statusneedsyousub = mở mục nhập để xem lý do.

linux.import.statusreadytoreview = { $count ->
   *[other] { $display } bản nhập sẵn sàng để xem lại
}

linux.import.statusreadytoreviewsub = mở mục nhập để xem lại và bắt đầu.

linux.import.statusrow.a11y = nhập, { $detail }.

linux.import.steperror = bước này không hoàn tất được. thử lại.

linux.import.storeerror = không đọc được các bản nhập trên máy tính này. chưa có gì bị gỡ.

linux.import.tile.a11y = nhập, { $state }. { $detail }.

linux.import.tilediscovery = { $count ->
   *[other] { $count } bản xuất có thể nhập
}

linux.import.tilediscoverya11y = { $count ->
   *[other] nhập, { $count } bản xuất có thể nhập
}

linux.import.trynow.a11y = thử { $name } ngay

linux.import.uploadexpired = nhật ký của bạn không còn giữ bản nhập chưa xong này. thử lại để bắt đầu lại.

linux.import.waitforjournal = bản nhập chờ trên thiết bị này cho đến khi bạn kết nối nhật ký.

linux.import.waitformark = bản nhập chờ cho đến khi bạn xác nhận dấu nhận biết của nhật ký.

linux.import.waitforupdate = bản nhập chờ cho đến khi nhật ký của bạn được cập nhật.

linux.import.waiting = đang chờ

linux.import.waitingcount = { $count ->
   *[other] { $count } đang chờ
}

linux.import.waitingdetail = đang chờ vào nhật ký của bạn

linux.import.waitingforjournal = đang chờ đi vào nhật ký của bạn.

linux.import.waitingforjournalshort = đang chờ nhật ký của bạn

linux.import.waitingforyourreview = đang chờ bạn xem lại

linux.import.waitingreconnect = đang chờ nhật ký của bạn kết nối lại.

linux.journalmark.journal = nhật ký: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = nhật ký: nhật ký của bạn

linux.journalmark.journalnotpaired = nhật ký: chưa ghép nối

linux.journalmark.journalsmarkunavailableright = dấu nhận biết của nhật ký: hiện không có sẵn

linux.journalmark.markwordsyougavedon = hai từ dấu nhận biết bạn nhập không khớp với dấu nhận biết của nhật ký nên máy tính này chưa ghép nối. kiểm tra lại hai từ, lấy liên kết ghép nối mới từ nhật ký của bạn rồi ghép nối lại.

linux.journalmark.markwordsyougavedon2 = hai từ dấu nhận biết bạn nhập không khớp với dấu nhận biết của nhật ký.

linux.journalmark.notchangedcurrentpairingstays = không thay đổi. ghép nối hiện tại vẫn giữ nguyên. những gì máy tính này đang giữ chưa hề đi tới nhật ký đó qua liên kết này.

linux.journalmark.notpairedgetfreshpairing = chưa ghép nối. lấy liên kết ghép nối mới từ nhật ký của bạn rồi ghép nối máy tính này.

linux.journalmark.pairingcancelledcurrentpairingstays = đã dừng ghép nối. ghép nối hiện tại vẫn giữ nguyên.

linux.journalmark.pairingcancelledgetfreshpairing = đã dừng ghép nối. lấy liên kết ghép nối mới từ nhật ký của bạn rồi ghép nối lại khi bạn sẵn sàng.

linux.journalmark.pastepairinglinkfromjournal = dán liên kết ghép nối từ nhật ký của bạn, rồi nhấn enter:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = không thiết lập được: liên kết ghép nối không hợp lệ.

linux.journalmark.yousaidthismarkdoesn = bạn đã cho biết dấu nhận biết này không khớp với dấu nhận biết nhật ký đang hiện nên máy tính này chưa ghép nối. có thể bạn đã dán nhầm liên kết, hoặc có sự cố. lấy liên kết ghép nối mới từ nhật ký của bạn rồi ghép nối lại, hoặc gửi email tới { $literal1 } để sol pbc hỗ trợ.

linux.metadata.autostartcomment = ứng dụng solstone nhận những gì bạn chia sẻ với ứng dụng, và tất cả đi vào nhật ký của bạn

linux.metadata.autostartname = ứng dụng solstone

linux.metadata.gnomedescription = trình trợ giúp hoạt động trên máy tính cho { $command }

linux.metadata.gnomename = trình trợ giúp hoạt động solstone

linux.metadata.kwindescription = trình trợ giúp hoạt động KWin cho { $command }

linux.metadata.kwinname = trình trợ giúp hoạt động solstone

linux.metadata.name = solstone

linux.metadata.packagedescription = ứng dụng solstone cho linux. ứng dụng nhận màn hình và âm thanh bạn chia sẻ với ứng dụng, và tất cả đi vào nhật ký của bạn.

linux.metadata.packagesummary = ứng dụng solstone cho linux: những gì bạn chia sẻ đi vào nhật ký của bạn

linux.metadata.service = ứng dụng solstone cho linux

linux.notification.copied = đã sao chép

linux.notification.screenelementsmissing = không bắt đầu tiếp nhận màn hình được: { $literal1 } thiếu { $elements }. cài các gói plugin { $literal1 } { $literal2 }, good và base bằng trình quản lý gói, rồi chọn thử lại trên trang màn hình.

linux.notification.screenelementsmissingx11 = không bắt đầu tiếp nhận màn hình được: { $literal1 } thiếu { $elements }. cài các gói plugin { $literal1 } good và base bằng trình quản lý gói, rồi chọn thử lại trên trang màn hình.

linux.pair.abandon = ghép nối lại từ đầu?

linux.pair.abandonbody = ghép nối lại từ đầu sẽ xóa lần ghép nối chưa xong này tại đây. bạn sẽ cần liên kết mới từ nhật ký của bạn.

linux.pair.alreadypaired = máy tính này đã ghép nối rồi. ghép nối hiện tại không thay đổi.

linux.pair.cancel = hủy

linux.pair.checking = đang kiểm tra kết nối…

linux.pair.cleared = đã xóa ghép nối chưa xong trên máy tính này. lấy liên kết ghép nối mới từ nhật ký của bạn.

linux.pair.compare = đối chiếu cả hai hình, màu sắc và góc của hai hình, cùng cả hai từ với dấu nhận biết trong trang kết nối mạng của nhật ký.

linux.pair.connected = đã kết nối tới nhật ký của bạn

linux.pair.continue = tiếp tục

linux.pair.details = dấu nhận biết đầy đủ

linux.pair.disconnect = ngắt kết nối máy tính này

linux.pair.disconnectbody = những gì đã đến nhật ký của bạn vẫn ở đó. sẽ không còn gì từ máy tính này đi vào nhật ký nữa, và mọi thứ còn đang chờ sẽ đi tới nhật ký bạn ghép nối tiếp theo. nhật ký cũ vẫn có thể liệt kê máy tính này cho đến khi bạn gỡ ở đó.

linux.pair.disconnectfailed = không ngắt kết nối xong máy tính này được. khởi động lại ứng dụng solstone rồi kiểm tra ghép nối.

linux.pair.disconnectfirst = máy tính này đã ghép nối rồi. ngắt kết nối máy tính này trước để ghép nối nhật ký mới. ghép nối hiện tại không thay đổi.

linux.pair.disconnecttitle = ngắt kết nối máy tính này?

linux.pair.ended = ghép nối này đã kết thúc

linux.pair.endedbody = thiết bị này cần ghép nối mới để kết nối tới nhật ký của bạn.

linux.pair.incompatible = máy tính này đã lưu một ghép nối không thể thay thế tại đây. ghép nối hiện tại không thay đổi.

linux.pair.incomplete = dấu nhận biết cần cả hai màu, hai hình, hai góc rồi đến hai từ.

linux.pair.insecurerelay = liên kết này dùng địa chỉ máy chủ chuyển tiếp không có HTTPS. lấy liên kết ghép nối mới từ nhật ký của bạn.

linux.pair.intact = ghép nối hiện tại của bạn không thay đổi.

linux.pair.interrupted = việc ghép nối đã dừng trước khi bạn kiểm tra dấu nhận biết. mở liên kết mới từ nhật ký của bạn.

linux.pair.invalid = liên kết ghép nối này không dùng được. lấy liên kết mới từ nhật ký của bạn.

linux.pair.keep = giữ lần thử này

linux.pair.keeppaired = giữ ghép nối

linux.pair.link = dùng liên kết mới

linux.pair.local = ghép nối với nhật ký trên máy tính này?

linux.pair.localcheck = kiểm tra dấu nhận biết trong trang kết nối mạng của nhật ký trước khi ghép nối.

linux.pair.localfail = không xác minh được nhật ký trên máy tính này. mở nhật ký dưới cùng tài khoản đăng nhập máy tính rồi thử lại.

linux.pair.localmismatch = nhật ký trên máy tính này không khớp với liên kết ghép nối. bắt đầu lại từ nhật ký của bạn.

linux.pair.mismatch = hai dấu nhận biết không khớp. lấy liên kết ghép nối mới từ nhật ký của bạn.

linux.pair.nothingtoclear = không có ghép nối chưa xong nào để xóa.

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = còn một bước nữa: kiểm tra dấu nhận biết của nhật ký.{ $ws1 }{ $ws2 }dấu nhận biết của nhật ký: { $spoken }{ $ws1 }{ $ws1 }nhật ký của bạn hiện đúng dấu nhận biết này trong trang kết nối mạng. dấu nhận biết phải khớp hoàn toàn.{ $ws1 }có khớp với nhật ký của bạn không? gõ { $literal3 } hoặc { $literal4 }:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = còn một bước nữa: kiểm tra dấu nhận biết của nhật ký.{ $ws1 }{ $ws2 }dấu nhận biết của nhật ký: hiện không có sẵn{ $ws1 }{ $ws1 }không xác minh được.{ $ws1 }máy tính này không tính ra được dấu nhận biết của nhật ký nên không có gì để đối chiếu. chỉ gõ { $literal3 } nếu bạn chắc chắn liên kết đến từ nhật ký của bạn.{ $ws1 }gõ { $literal3 } để vẫn ghép nối, hoặc { $literal4 } để dừng:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = đã dừng ghép nối. những gì máy tính này đang giữ chưa hề đi tới nhật ký đó qua liên kết này. lấy liên kết ghép nối mới từ nhật ký của bạn rồi chạy lại thiết lập ban đầu khi bạn sẵn sàng.

linux.pair.pending = tiến độ của bạn vẫn ở trên thiết bị này. thử lại để ghép nối xong.

linux.pair.restart = ghép nối lại từ đầu

linux.pair.retained = ghép nối của bạn vẫn ở trên thiết bị này. kiểm tra xem nhật ký của bạn có đang chạy không rồi thử lại.

linux.pair.stopapp = dừng ứng dụng solstone trước khi chạy lệnh này, rồi khởi động lại sau.

linux.pair.storage = không đọc hoặc lưu được thông tin ghép nối trên máy tính này.

linux.pair.terminal = nhập đầy đủ dấu nhận biết từ trang kết nối mạng trong nhật ký của bạn. bạn có thể chỉ gõ các từ và con số theo đúng thứ tự, cách nhau bằng dấu cách.

linux.pair.themarkwordsyougavedontmatchthejournalsma = hai từ dấu nhận biết bạn nhập không khớp với dấu nhận biết của nhật ký nên máy tính này chưa ghép nối, và những gì máy tính này đang giữ chưa hề đi tới nhật ký đó qua liên kết này. kiểm tra lại hai từ, lấy liên kết ghép nối mới từ nhật ký của bạn rồi chạy lại thiết lập ban đầu.

linux.pair.thiscomputercouldntworkoutthejournalsmarks = máy tính này không tính ra được dấu nhận biết của nhật ký nên không đối chiếu được hai từ bạn nhập. máy tính này chưa ghép nối, và những gì máy tính này đang giữ chưa hề đi tới nhật ký đó qua liên kết này. lấy liên kết ghép nối mới từ nhật ký của bạn rồi chạy thiết lập ban đầu trong terminal để tự quyết định.

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = máy tính này không tính ra được dấu nhận biết của nhật ký nên không đối chiếu được hai từ bạn nhập. đang chờ bạn xác nhận dấu nhận biết của nhật ký. những gì đang chờ sẽ không đi vào nhật ký cho đến khi bạn xác nhận. chạy { $literal1 } trong terminal để tự quyết định.

linux.pair.unfinished = ghép nối chưa được xác nhận

linux.pair.unknown = không xác minh được kết nối

linux.pair.unreadable = không hiện được dấu nhận biết của nhật ký. thử lại trước khi ghép nối.

linux.pair.whenyourereadyrunsolstonelinuxconfirm = khi sẵn sàng, chạy: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = bạn đã cho biết dấu nhận biết này không khớp với dấu nhận biết nhật ký đang hiện nên máy tính này chưa ghép nối, và những gì máy tính này đang giữ chưa hề đi tới nhật ký đó qua liên kết này. có thể bạn đã dán nhầm liên kết, hoặc có sự cố. lấy liên kết ghép nối mới từ nhật ký của bạn rồi chạy lại thiết lập ban đầu, hoặc gửi email tới { $literal1 } để sol pbc hỗ trợ.

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = không kết nối được tới màn hình nền để kiểm tra xem cần gì

linux.panel.couldnotreachthesolstoneappx = không kết nối được tới ứng dụng solstone: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = không kết nối được tới màn hình nền này để xem cần gì.

linux.panel.donethepaneliconisinyourpanelnow = xong. biểu tượng đã có trên thanh hệ thống của bạn.

linux.panel.dontaskagain = không hỏi lại

linux.panel.erroractivityhelperassetsdirectorynotfound = lỗi: không tìm thấy thư mục tài nguyên trình trợ giúp hoạt động

linux.panel.errorfailedtocopygnomeactivityhelperx = lỗi: không sao chép được trình trợ giúp hoạt động { $literal1 }: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = lỗi: không sao chép được trình trợ giúp hoạt động { $literal1 }: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = lỗi: không tìm thấy tài nguyên trình trợ giúp hoạt động trong { $source }

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 } trả về câu trả lời không rõ: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 } đã cài tiện ích mở rộng nhưng không bật được

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 } đang đặt để không tải tiện ích mở rộng nên biểu tượng trên thanh hệ thống không hiện lại theo cách này được

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = { $literal1 } cần một tiện ích mở rộng để biểu tượng trên thanh hệ thống có thể hiện. biểu tượng đó là nơi có nút tạm dừng và tiếp tục.

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 } đã nhận tiện ích mở rộng nhưng biểu tượng trên thanh hệ thống chưa hiện. chạy { $literal2 } doctor để xem đang dừng ở đâu.

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 } đã nhận tiện ích mở rộng nhưng biểu tượng trên thanh hệ thống chưa hiện. chờ chút rồi chạy: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 } sẽ hỏi bạn xác nhận. chấp nhận để thêm tiện ích mở rộng cho biểu tượng trên thanh hệ thống.

linux.panel.gnomewouldnotturntheextensionon = { $literal1 } không bật được tiện ích mở rộng

linux.panel.installedactivityhelperassetstouserdatadirect = đã cài tài nguyên trình trợ giúp hoạt động vào thư mục dữ liệu của người dùng.

linux.panel.logoutandbackinthenrunthisagain = đăng xuất khỏi máy tính rồi đăng nhập lại, sau đó chạy lại.

linux.panel.nochangeyoucanrunthisagainanytime = không thay đổi. bạn có thể chạy lại lúc nào cũng được.

linux.panel.noinstalledappindicatorextensiontoturnon = không có tiện ích mở rộng appindicator nào đã cài để bật

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = lưu ý: bạn phải tự bật tiện ích mở rộng hoặc tập lệnh trong phiên màn hình nền.

linux.panel.nothingherecansetupapanelicononthisdesktop = không có gì ở đây thiết lập được biểu tượng trên thanh hệ thống cho màn hình nền này.

linux.panel.nothingtodo = không có gì để làm.

linux.panel.nothingtosetuphere = không có gì để thiết lập ở đây.

linux.panel.notnow = để sau

linux.panel.notrunning = ứng dụng solstone chưa chạy nên không có gì để tạm dừng hoặc tiếp tục.

linux.panel.pausedforminutes = { $count ->
   *[other] đã tạm dừng { $count } phút. chạy { $literal1 } resume để kết thúc sớm hơn.
}

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = đã tạm dừng. chạy { $literal1 } resume khi bạn muốn tiếp tục.

linux.panel.setitup = thiết lập

linux.panel.solstoneapp = ứng dụng solstone

linux.panel.thedownloadedextensioncouldnotbeunpacked = không giải nén được tiện ích mở rộng đã tải xuống

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = không tải xuống được tiện ích mở rộng; kiểm tra kết nối mạng

linux.panel.thegnomeextensionisalreadyonifthepanelicon = tiện ích mở rộng { $literal1 } đã bật. nếu biểu tượng trên thanh hệ thống vẫn thiếu, đăng xuất khỏi máy tính rồi đăng nhập lại.

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = tiện ích mở rộng { $literal1 } đã cài nhưng đang tắt. đang bật…

linux.panel.thepaneliconextensionisinstalledbutgnomehas = tiện ích mở rộng cho biểu tượng trên thanh hệ thống đã cài nhưng { $literal1 } chưa nhận.

linux.panel.thepaneliconextensionisinstalledlogoutandba = đã cài tiện ích mở rộng cho biểu tượng trên thanh hệ thống. đăng xuất khỏi máy tính rồi đăng nhập lại, sau đó chạy lại { $literal1 }.

linux.panel.thepaneliconisalreadyavailableonthisdesktop = biểu tượng trên thanh hệ thống đã có sẵn trên màn hình nền này.

linux.panel.thepaneliconisnotsetupx = biểu tượng trên thanh hệ thống chưa thiết lập: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = biểu tượng trên thanh hệ thống đã sẵn sàng. tạm dừng và tiếp tục đã có ở đó.

linux.panel.thesolstoneappisnotrunningsothereisnothing = ứng dụng solstone chưa chạy nên không có gì để tạm dừng hoặc tiếp tục.

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = màn hình nền này không cho phép cài tiện ích mở rộng

linux.panelicon.resumed = đã tiếp tục.

linux.pill.refusedwaitingcount = { $count ->
   *[other] ghép nối lại · { $count } đang chờ
}

linux.pill.syncingcount = { $count ->
   *[other] { $count } đang đồng bộ
}

linux.pill.syncinglinger = đang đồng bộ

linux.pill.waitingcount = { $count ->
   *[other] { $count } đang chờ
}

linux.pill.waitingunconfirmed = đang chờ đồng bộ

linux.screenshots.bringcount = { $count ->
   *[other] đưa vào { $formatted } ảnh chụp màn hình
}

linux.screenshots.missinggeneric = thư mục ảnh chụp màn hình không còn trên máy tính này nữa.

linux.screenshots.refusedcount = { $count ->
   *[other] { $formatted } ảnh chụp màn hình không vào được nên vẫn ở trong thư mục.
}

linux.screenshots.total = { $count ->
   *[other] { $formatted } ảnh chụp màn hình
}

linux.screenshots.unreadable = không đọc được { $folder }.

linux.screenshots.unreadablecount = { $count ->
   *[other] không đọc được { $formatted } ảnh chụp màn hình.
}

linux.screenshots.unreadablegeneric = không đọc được thư mục ảnh chụp màn hình.

linux.service.currentexecutablehasnoparentdirectory = tệp chạy hiện tại không có thư mục cha

linux.service.errorremovingxx = lỗi khi gỡ { $value1 }: { $error }

linux.service.errorwritingservicefilesx = lỗi khi ghi tệp dịch vụ: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = chưa đặt HOME; không tìm được tệp dịch vụ của người dùng

linux.service.invalidservicepid = PID dịch vụ không hợp lệ

linux.service.keepsrunningafterlogout = ứng dụng solstone vẫn chạy sau khi bạn đăng xuất khỏi máy tính và tự khởi động cùng máy. để làm vậy, ứng dụng đã bật lingering cho tài khoản đăng nhập của bạn nên các dịch vụ nền khác cũng vẫn chạy. để tắt lingering: { $literal1 }

linux.service.loginstartunchanged = không thay đổi được khởi động cùng máy.

linux.service.loginstartunchangeddetail = không thay đổi được khởi động cùng máy: { $error }. kiểm tra bằng { $literal1 } hoặc truy cập { $literal2 }.

linux.service.removed = đã gỡ { $value1 }

linux.service.servicepidunavailable = PID dịch vụ không có sẵn

linux.service.servicerestartfailedx = không khởi động lại được dịch vụ: { $error }

linux.service.stopsafterlogout = ứng dụng solstone dừng khi bạn đăng xuất khỏi máy tính này, và sau khi khởi động lại sẽ vẫn tắt cho đến khi bạn đăng nhập máy tính. để giữ ứng dụng chạy: { $literal1 }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = systemctl không khởi động lại được { $literal1 }.service:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = không tìm thấy systemctl

linux.service.systemctlstopfailed = lệnh systemctl stop không thành công

linux.service.warningcouldnotremoveerror = cảnh báo: không gỡ được { $value1 }: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = cảnh báo: không gỡ được hết đăng ký trình duyệt: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = cảnh báo: không ghi được hết đăng ký trình duyệt: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = cảnh báo: lệnh systemctl enable --now không thành công; chạy "{ $literal1 }" để xem lỗi

linux.service.warningsystemctlenablenowfailedxrunsystemctl = cảnh báo: lệnh systemctl enable --now không thành công: { $error }; chạy "{ $literal1 }" sau khi systemd sẵn sàng

linux.service.warningsystemctlstartfailedrunsystemctluserst = cảnh báo: lệnh systemctl start không thành công; chạy "{ $literal1 }" để xem lỗi

linux.service.warningsystemctlstartfailedxrunsystemctluser = cảnh báo: lệnh systemctl start không thành công: { $error }; chạy "{ $literal1 }" sau khi systemd sẵn sàng

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = cảnh báo: lệnh systemctl { $operation } không thành công; chạy "{ $literal1 } { $operation }" để xem lỗi

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = cảnh báo: lệnh systemctl { $operation } không thành công: { $error }; chạy "{ $literal1 } { $operation }" sau khi systemd sẵn sàng

linux.service.wrotex = đã ghi { $value1 }

linux.shared.cli.versionlastknown = { $value1 } (lần cuối còn biết)

linux.shared.copy.connected = đã kết nối

linux.shared.copy.status = trạng thái

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = nhật ký của bạn hiển thị đúng dấu nhận biết này trong trang kết nối mạng. dấu nhận biết phải khớp hoàn toàn.

linux.shared.health.unknown = không rõ

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = confirm không hỏi được bạn về dấu nhận biết của nhật ký tại đây. chạy lệnh trong terminal, hoặc truyền hai từ của dấu nhận biết bằng --mark "word word".

linux.shared.pair.couldntverify = không xác minh được.

linux.shared.pair.doesthismatchyourjournaltypeyesorno = có khớp với nhật ký của bạn không? gõ { $literal1 } hoặc { $literal2 }:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = truyền hai từ dấu nhận biết của nhật ký, như { $literal1 }.

linux.shared.pair.notpaired = chưa ghép nối.

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = setup không hỏi được bạn về dấu nhận biết của nhật ký tại đây. chạy lệnh trong terminal, hoặc truyền hai từ của dấu nhận biết bằng --mark "word word".

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = hai từ của dấu nhận biết trên trang kết nối mạng trong nhật ký của bạn. cần dùng khi không có terminal để hỏi bạn.

linux.shared.pair.typecontinuetopairanywayorcanceltostop = gõ { $literal1 } để vẫn ghép nối, hoặc { $literal2 } để dừng:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = đang chờ bạn xác nhận dấu nhận biết của nhật ký. những gì đang chờ sẽ không đi vào nhật ký cho đến khi bạn xác nhận.

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = dấu nhận biết của nhật ký đã được xác nhận. không có gì để làm.

linux.shared.tray.offline = ngoại tuyến

linux.sharedsources.also = cũng có trên

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = từ { $count } thiết bị khác

linux.sharedsources.one = từ thiết bị khác

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = hoạt động vẫn đang bật.

linux.shell.afternoon = chào buổi chiều

linux.shell.amountsince = { $total }, từ { $date }

linux.shell.attention = cần bạn xem

linux.shell.browserroomfull = hiện không còn chỗ cho trang trình duyệt mới.

linux.shell.browserunavailable = hiện không khởi động được trang trình duyệt.

linux.shell.checking = đang kiểm tra…

linux.shell.evening = chào buổi tối

linux.shell.hourcount = { $count ->
   *[other] { $display } giờ
}

linux.shell.hoursago = { $count ->
   *[other] { $display } giờ trước
}

linux.shell.intakeunreadable = không đọc được bản ghi về lượng đã tiếp nhận.

linux.shell.itemcount = { $count ->
   *[other] { $display } mục
}

linux.shell.lateafternoon = chào buổi chiều

linux.shell.lessthanminute = chưa tới một phút

linux.shell.lessthanminuteleft = đã tạm dừng, còn chưa tới một phút

linux.shell.minutecount = { $count ->
   *[other] { $display } phút
}

linux.shell.minutesago = { $minutes } phút trước

linux.shell.month.april = tháng 4

linux.shell.month.august = tháng 8

linux.shell.month.december = tháng 12

linux.shell.month.february = tháng 2

linux.shell.month.january = tháng 1

linux.shell.month.july = tháng 7

linux.shell.month.june = tháng 6

linux.shell.month.march = tháng 3

linux.shell.month.may = tháng 5

linux.shell.month.november = tháng 11

linux.shell.month.october = tháng 10

linux.shell.month.september = tháng 9

linux.shell.monthday = { $day } { $month }

linux.shell.monthdayyear = { $day } { $month }, { $year }

linux.shell.morning = chào buổi sáng

linux.shell.notecount = { $count ->
   *[other] { $display } ghi chú
}

linux.shell.pagecount = { $count ->
   *[other] { $display } trang
}

linux.shell.pauseminutesleft = { $count ->
   *[other] đã tạm dừng, còn { $count } phút
}

linux.shell.readytosetup = sẵn sàng để thiết lập

linux.shell.screenactivityfailed = không lưu được hoạt động trên máy tính.

linux.shell.screenmissingplugin = thiếu plugin { $literal1 }.

linux.shell.screensharingnotallowed = chưa được phép chia sẻ màn hình.

linux.shell.screenshotcount = { $count ->
   *[other] { $display } ảnh chụp màn hình
}

linux.shell.screenstartfailed = không bắt đầu được tiếp nhận màn hình.

linux.shell.settingup = đang thiết lập

linux.shell.terminalrestarting = việc tiếp nhận terminal không duy trì được.

linux.shell.terminaltmuxmissing = không tìm thấy { $literal1 }.

linux.shell.terminalunavailable = hiện không khởi động được phiên terminal.

linux.shell.terminalwaitinglegacy = solstone cho { $literal1 } vẫn còn cài trên máy.

linux.shell.tileneedsattention = { $source } cần bạn xem

linux.shell.untilresume = đã tạm dừng cho đến khi tiếp tục

linux.shell.withactivity = có hoạt động

linux.shell.withaudio = có âm thanh

linux.shell.withaudioactivity = có âm thanh và hoạt động

linux.shell.yesterday = hôm qua

linux.state.stoppedbyanerrorrestarting = đã dừng do lỗi, đang khởi động lại

linux.state.terminalisoff = terminal đang tắt

linux.state.terminalrunning = đang chạy

linux.state.tmuxnotfound = không tìm thấy { $literal1 }

linux.state.waitingsolstonefortmuxisstillinstalled = đang chờ: solstone cho { $literal1 } vẫn còn cài trên máy. bật terminal trong ứng dụng, hoặc chạy `{ $literal2 } terminal on`, để chuyển sang

linux.status.browsernobrowserconnected = trình duyệt: chưa kết nối trình duyệt nào

linux.status.browserthesolstoneappisnotrunning = trình duyệt: ứng dụng solstone chưa chạy

linux.status.heldoldestdays = { $count ->
   *[other] cũ nhất { $count } ngày
}

linux.status.heldsegments = { $count ->
   *[other] đang giữ: { $count } đoạn chưa gửi
}

linux.status.heldsummary = { $held }, { $oldest }

linux.status.pausedsononewpagesaretaken = { $ws1 }đã tạm dừng nên không nhận trang mới

linux.status.theroomforbrowserpagesonthis = { $ws1 }chỗ chứa trang trình duyệt trên máy tính này đã đầy nên không nhận trang mới cho đến khi một số trang vào nhật ký của bạn

linux.sync.checkingjournal = đang kiểm tra nhật ký...

linux.sync.checkingx = đang kiểm tra { $day }...

linux.sync.probefailednextinxs = { $count ->
   *[other] không kiểm tra thử được, thử lại sau { $count } giây
}

linux.sync.probingjournal = đang kiểm tra thử nhật ký...

linux.sync.syncing = đang đồng bộ...

linux.sync.uploadingx = đang tải lên { $segment-key }

linux.sync.xsuntilprobe = { $count ->
   *[other] { $count } giây nữa kiểm tra thử
}

linux.synchealth.ifyourecentlyresetjournal = nếu bạn mới đặt lại nhật ký, hãy ghép nối lại thiết bị này.

linux.synchealth.thisislesscertainthan = điều này kém chắc chắn hơn kết nối trực tiếp.

linux.technical.delete = xóa

linux.technical.heldnote = các mục đang giữ trên máy tính này không gửi được hoặc chưa hoàn tất. ứng dụng tự thử lại các mục bị từ chối. chỉ xóa một mục tại đây nếu bạn không muốn giữ.

linux.technical.removeconfirm = xóa mục đang giữ này khỏi máy tính này? thao tác này không hoàn tác được.

linux.technical.removefailed = lúc này không xóa được mục đó. thử lại sau một lát.

linux.technical.removing = đang xóa…

linux.terminal.control.bringold = đang chuyển phần đang chờ sang

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation } ứng dụng solstone chưa chạy; thay đổi này có hiệu lực khi ứng dụng khởi động.

linux.terminal.control.couldnotmovesolstonetmux = không chuyển solstone cho { $literal1 } vào được: { $error }

linux.terminal.control.couldnotreachsolstoneapp = không kết nối được tới ứng dụng solstone: { $error }

linux.terminal.control.couldnotrecordmoveyet = chưa ghi nhận được việc chuyển: { $error }

linux.terminal.control.couldnotsavethaterror = không lưu được: { $error }

linux.terminal.control.couldntusefolder = { $ws1 }không dùng được { $folder }: có mục bên trong không đọc được

linux.terminal.control.couldntusefoldererror = { $ws1 }không dùng được { $folder }: { $error } (chi tiết trong { $record }; trợ giúp: { $literal1 })

linux.terminal.control.finishing = đang hoàn tất

linux.terminal.control.ignoredsettingkey = { $ws1 }đã bỏ qua cài đặt: { $key }

linux.terminal.control.isoff = terminal đang tắt.

linux.terminal.control.ison = terminal đang bật.

linux.terminal.control.morethanoneoldpairing = { $ws1 }có nhiều hơn một ghép nối cũ: { $value1 }

linux.terminal.control.moving = đang chuyển solstone cho tmux vào.

linux.terminal.control.movingsolstonetmuxneedsok = cần bạn đồng ý để chuyển solstone cho { $literal1 } vào. chạy lệnh này trong terminal, hoặc thêm --yes vào `terminal adopt-{ $literal1 }`.

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }đang chuyển solstone cho { $literal2 } vào: { $phase }

linux.terminal.control.newterminalhistory = { $ws1 }bắt đầu lịch sử terminal mới từ đây, phần đã có trong nhật ký của bạn vẫn giữ nguyên

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }bắt đầu lịch sử terminal mới từ đây, phần đã có trong nhật ký của bạn vẫn giữ nguyên ({ $reason })

linux.terminal.control.nosolstonetmuxmove = không có solstone cho { $literal1 } để chuyển vào.

linux.terminal.control.oldsegmentsheldcount = { $count ->
   *[other] { $ws1 }đang giữ lại { $count } đoạn cũ
}

linux.terminal.control.problem = { $ws1 }sự cố: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = không đọc được bản ghi chuyển solstone cho { $literal1 }: { $value1 }. liên hệ hỗ trợ và đừng xóa bản ghi này.

linux.terminal.control.screenaudiorestartappafter = màn hình và âm thanh: khởi động lại ứng dụng sau khi đăng nhập vào màn hình nền tại đây

linux.terminal.control.screenisoff = màn hình, âm thanh và hoạt động trên máy tính đang tắt.

linux.terminal.control.screenison = màn hình, âm thanh và hoạt động trên máy tính đang bật.

linux.terminal.control.screenoffstatus = màn hình, âm thanh và hoạt động trên máy tính: tắt

linux.terminal.control.segmentsheldcount = { $count ->
   *[other] { $ws1 }đang giữ { $count } đoạn
}

linux.terminal.control.segmentsunfinishedcount = { $count ->
   *[other] { $ws1 }{ $count } đoạn chưa hoàn tất đang chờ terminal chạy lại
}

linux.terminal.control.segmentswaitingcount = { $count ->
   *[other] { $ws1 }{ $count } đoạn đang chờ tải lên
}

linux.terminal.control.solstoneappdidnotanswer = ứng dụng solstone không phản hồi kịp. thử lại sau một lát

linux.terminal.control.solstoneappdidnotanswer2 = ứng dụng solstone không phản hồi nên không có gì thay đổi. thử lại sau một lát.

linux.terminal.control.solstoneappisstartingtry = ứng dụng solstone đang khởi động. thử lại sau một lát.

linux.terminal.control.solstoneappisstillmoving = ứng dụng solstone vẫn đang chuyển solstone cho { $literal1 } vào; việc này sẽ tự hoàn tất.

linux.terminal.control.solstoneappneedsrestartingbefore = cần khởi động lại ứng dụng solstone trước khi chuyển solstone cho { $literal1 } vào.

linux.terminal.control.solstonetmuxhasalreadymoved = solstone cho { $literal1 } đã chuyển vào rồi.

linux.terminal.control.solstonetmuxhasmoved = solstone cho { $literal1 } đã chuyển vào.

linux.terminal.control.solstonetmuxhasmovedsolstone = solstone cho { $literal1 } đã chuyển vào. ứng dụng solstone sẽ hoàn tất phần còn lại khi khởi động.

linux.terminal.control.solstonetmuxisstillinstalled = solstone cho { $literal1 } vẫn còn cài trên máy tính này nên terminal tạm tắt

linux.terminal.control.stopold = đang dừng ứng dụng cũ

linux.terminal.control.thismovessolstonetmuxinto = thao tác này chuyển solstone cho { $literal1 } vào ứng dụng này, và bản cũ sẽ dừng vĩnh viễn. phần còn đang chờ sẽ đi vào nhật ký của bạn qua ứng dụng này, còn phần nào không gửi được vẫn ở trên máy tính này. nếu ứng dụng này chưa ghép nối, ứng dụng sẽ ghép nối với nhật ký mà solstone cho { $literal1 } đang dùng. chuyển ngay? [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.tmuxsegmentscount = { $count ->
   *[other] { $ws1 }{ $count } đoạn từ solstone cho { $literal2 } đang chờ tải lên
}

linux.terminal.control.waitinganswer = { $ws1 }đang chờ: { $answer }

linux.terminal.malformedcommand = lệnh sai định dạng

linux.terminal.reason.differentjournal = ứng dụng cũ dùng nhật ký khác

linux.terminal.reason.forbidden = nhật ký không cho phép

linux.terminal.reason.httpstatus = nhật ký trả về lỗi

linux.terminal.reason.httpstatuscode = nhật ký trả về lỗi { $code }

linux.terminal.reason.journaltooold = phiên bản nhật ký quá cũ

linux.terminal.reason.journalunreachable = không kết nối được tới nhật ký

linux.terminal.reason.nooldpairing = không tìm thấy ghép nối cũ

linux.terminal.reason.operationconflict = hai yêu cầu xung đột

linux.terminal.reason.other = sẽ tự thử lại

linux.terminal.reason.paireddevicenotfound = không tìm thấy ghép nối cũ

linux.terminal.reason.protocolunsupported = nhật ký cần cập nhật

linux.terminal.reason.replayforbidden = yêu cầu đó đã được dùng rồi

linux.terminal.reason.requestinvalid = yêu cầu không được chấp nhận

linux.terminal.reason.selfreplacement = ứng dụng cũ dùng cùng ghép nối

linux.terminal.reason.targetconflict = ghép nối cũ đã bị thay thế

linux.terminal.reason.twooldpairings = tìm thấy nhiều hơn một ghép nối cũ

linux.terminal.reason.unknowncode = lý do không rõ ({ $code })

linux.terminal.state.stoppedbyerrorrestartingerror = đã dừng do lỗi, đang khởi động lại: { $error }

linux.terminal.state.stoppedbyitself = bộ máy xử lý tự dừng

linux.terminal.takeover.couldnotremoveerror = không gỡ được { $value1 }: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 } không phải dịch vụ solstone cho { $literal1 } nên không có gì thay đổi.

linux.terminal.takeover.stillrunning = solstone cho { $literal1 } vẫn đang chạy.

linux.terminal.takeover.stillstopping = solstone cho { $literal1 } vẫn đang dừng.

linux.terminal.takeover.wouldnotstop = solstone cho { $literal1 } không dừng.

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = không lưu được cài đặt terminal: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = không bật được terminal: { $error }

linux.terminal.warning = cảnh báo: { $detail }

linux.tile.manage = quản lý trong mục ô

linux.tile.moreoptions = tùy chọn khác

linux.tile.notice.busy = quá nhiều ô đang mở trong nhật ký của bạn. đóng bớt ô không dùng hoặc thử lại sau.

linux.tile.notice.cantopenhere = không mở được ô trên máy tính này.

linux.tile.notice.closed = ô này đã đóng. mở lại từ trang chính nếu vẫn còn.

linux.tile.notice.offline = hiện không kết nối được tới nhật ký của bạn. kết nối lại để mở ô này.

linux.tile.reload = tải lại

linux.tile.reloadtile = tải lại ô

linux.tile.unpin = gỡ khỏi trang chính

linux.ui.terminalterminalstatus = terminal: { $terminal-status }

linux.welcome.alert = kết nối nhật ký của bạn để nhận cảnh báo.

linux.welcome.another = dùng máy tính khác

linux.welcome.back = ‹ quay lại

linux.welcome.begin = bắt đầu ghi nhớ

linux.welcome.confirm = khi bạn xác nhận, các ký ức đang chờ sẽ đi vào nhật ký này.

linux.welcome.connect = kết nối nhật ký của bạn

linux.welcome.connectsubmit = kết nối

linux.welcome.create = tạo nhật ký của bạn

linux.welcome.demodevices = thiết bị

linux.welcome.demonetwork = kết nối mạng

linux.welcome.demopair = ghép nối thiết bị

linux.welcome.existing = tôi đã có nhật ký

linux.welcome.find = mở trang tổng quan của nhật ký trên máy tính đang chạy nhật ký hoặc trên thiết bị nào đã ghép nối với nhật ký. trên điện thoại, bắt đầu từ "thêm". trong trang kết nối mạng, cuộn xuống phần thiết bị rồi chọn "ghép nối thiết bị".

linux.welcome.here = trên thiết bị này

linux.welcome.intro = bạn có thể bắt đầu ngay. ký ức của bạn chờ trên thiết bị này cho đến khi bạn kết nối nhật ký.

linux.welcome.legendbook = trong nhật ký của bạn

linux.welcome.legenddevice = trên thiết bị này

linux.welcome.legendplay = phát lại hiệu ứng

linux.welcome.linux = linux

linux.welcome.local = ký ức của bạn chờ trên thiết bị này cho đến khi bạn kết nối nhật ký.

linux.welcome.mac = mac

linux.welcome.range = kết nối nhật ký trước để bạn chỉ cần chọn lùi lại bao xa một lần.

linux.welcome.save = thiết bị này không lưu được lựa chọn của bạn. thử lại.

linux.welcome.saveretrying = thiết bị này chưa lưu được lựa chọn của bạn. khi ứng dụng solstone đang chạy, lựa chọn vẫn có hiệu lực và ứng dụng sẽ tiếp tục thử lưu.

linux.welcome.service = khởi động ứng dụng solstone từ trang chính để dùng liên kết ghép nối.

linux.welcome.some = một số ký ức đang chờ trên thiết bị này.

linux.welcome.startingdetail = đang khởi động ứng dụng solstone để bạn dán liên kết ghép nối.

linux.welcome.title = chào mừng bạn đến với solstone.

linux.welcome.unknown = thiết bị này chưa hiện được đầy đủ số lượng.

linux.welcome.waiting = { $count ->
   *[other] { $formatted } ký ức đang chờ
}

linux.welcome.where = chỉ cho tôi chỗ đó

linux.welcome.windows = windows

linux.window.addmore = thêm nguồn

linux.window.allcaughtup = đã xử lý xong tất cả

linux.window.audioactivityonly = trong mục màn hình, tắt "chỉ hoạt động trên máy tính", lưu cài đặt rồi khởi động lại ứng dụng.

linux.window.audiobreath = ứng dụng solstone nhận âm thanh cho nhật ký của bạn, kể cả khi màn hình tắt.

linux.window.audioinputs = micrô và âm thanh máy tính

linux.window.audiounavailable = kiểm tra cài đặt âm thanh của bạn, rồi tắt âm thanh và bật lại.

linux.window.available = có sẵn

linux.window.brightharbor = bright · harbor

linux.window.browserdiscard = bỏ các trang trình duyệt đang chờ

linux.window.browserdiscardcommit = bỏ các trang

linux.window.browserdiscardconfirm = các trang trình duyệt vẫn đang chờ vào nhật ký của bạn sẽ bị xóa khỏi máy tính này.

linux.window.browserdiscarded = đã bỏ

linux.window.browserdiscardfailed = không bỏ xong được. phần còn lại vẫn ở trên máy tính này.

linux.window.browserroomfull = chỗ chứa trang trình duyệt trên máy tính này đã đầy. không nhận thêm trang mới cho đến khi các trang đang chờ vào nhật ký của bạn hoặc bạn bỏ các trang đó.

linux.window.browsers = trình duyệt

linux.window.browsersbreath = trên các trang web bạn cho phép, tiện ích mở rộng solstone nhận văn bản và bố cục sơ lược của trang, và tất cả đi vào nhật ký của bạn.

linux.window.browsersgap = các trang đi vào từ tiện ích mở rộng solstone. không có công tắc ở đây.

linux.window.cancel = hủy

linux.window.checkingyourjournal = đang kiểm tra nhật ký của bạn.

linux.window.choosefiles = chọn tệp…

linux.window.choosenewdownloadname = chọn tên mới để giữ tệp hiện có

linux.window.close = đóng

linux.window.connectajournal = kết nối nhật ký

linux.window.connected = đã kết nối

linux.window.connection = kết nối

linux.window.everythinginyourjournal = tất cả đã ở trong nhật ký của bạn

linux.window.exitfullscreen = thoát toàn màn hình

linux.window.files = tệp

linux.window.foregroundtitleurlidle = { $route }; ở phía trước { $foreground }; tiêu đề { $title }; url { $url }; nghỉ { $idle }

linux.window.goesalongwithit = đi kèm với mục này

linux.window.help = trợ giúp

linux.window.home = ‹ trang chính

linux.window.home.vcb176487 = trang chính

linux.window.import = nhập

linux.window.keptonthiscomputer = giữ trên máy tính này

linux.window.keptpartial = { $size } (không đầy đủ)

linux.window.kilobytes = { $size } KB

linux.window.lastreached = kết nối lần cuối

linux.window.lasttakenin = nhận lần cuối

linux.window.leftout = không đưa vào

linux.window.megabytes = { $size } MB

linux.window.nothingyet = chưa có gì

linux.window.notpaired = chưa ghép nối

linux.window.obsidian = { $literal1 }

linux.window.offsub = bật lúc nào cũng được.

linux.window.ok = ok

linux.window.onthisdevice = trên thiết bị này

linux.window.pause = tạm dừng ▾

linux.window.recent = gần đây

linux.window.remove = gỡ

linux.window.remove.vf022f0fa = gỡ { $value1 }?

linux.window.resume = tiếp tục

linux.window.screen = màn hình

linux.window.screenactivityfailed = không lưu được hoạt động trên máy tính vào máy này. kiểm tra dung lượng trống rồi chọn thử lại.

linux.window.screenaudioandactivitystillon = âm thanh và hoạt động vẫn đang bật.

linux.window.screenaudiostillon = âm thanh vẫn đang bật.

linux.window.screenbreath = ứng dụng solstone nhận những gì trên màn hình của bạn cho nhật ký. hoạt động trên máy tính tự bật cùng màn hình trừ khi bạn tắt bên dưới.

linux.window.screenloginunavailable = không kiểm tra được phiên nào đang ở phía trước.

linux.window.screenloginunavailabledetail = không kiểm tra được phiên nào đang ở phía trước. kiểm tra xem { $literal1 } có đang chạy không, rồi chọn thử lại.

linux.window.screenmissingelements = không bắt đầu tiếp nhận màn hình được: { $literal1 } thiếu { $elements }. cài các gói plugin { $literal1 } { $literal2 }, good và base bằng trình quản lý gói, rồi chọn thử lại.

linux.window.screenmissingelementsx11 = không bắt đầu tiếp nhận màn hình được: { $literal1 } thiếu { $elements }. cài các gói plugin { $literal1 } good và base bằng trình quản lý gói, rồi chọn thử lại.

linux.window.screenretrying = việc tiếp nhận màn hình không bắt đầu ở lần thử đầu. sẽ thử lại sau một lát.

linux.window.screensharingnotallowed = chưa được phép chia sẻ màn hình. chọn thử lại để chia sẻ màn hình, hoặc tắt màn hình để dừng hoạt động trên máy tính.

linux.window.screensound = âm thanh gồm micrô và âm thanh máy tính phát ra. nếu một bên không có sẵn, bên kia vẫn vào nhật ký.

linux.window.screenstartfailed = không bắt đầu được tiếp nhận màn hình.

linux.window.screenunreachable = không kết nối được tới màn hình nền.

linux.window.screenunreachabledetail = không kết nối được tới phiên màn hình nền. chọn thử lại, hoặc đăng xuất khỏi máy tính rồi đăng nhập lại.

linux.window.screenwaiting = đang chờ nhận màn hình.

linux.window.sidebar = thanh bên

linux.window.sofar = đến hiện tại

linux.window.somethingyouwereaddingdidntfinish = việc lưu mục bạn đang thêm không hoàn tất. hãy thêm lại.

linux.window.sources = nguồn

linux.window.startatlogin = khởi động cùng máy

linux.window.startsatlogin = ứng dụng solstone khởi chạy khi bạn đăng nhập vào máy tính này.

linux.window.status = trạng thái

linux.window.status.vaff1290e = ‹ trạng thái

linux.window.takeoutphotos.action.addmissingparts = thêm phần còn thiếu…

linux.window.takeoutphotos.action.addmoreparts = thêm phần khác…

linux.window.takeoutphotos.action.cancel = hủy

linux.window.takeoutphotos.action.cancelimport = hủy nhập

linux.window.takeoutphotos.action.cancelscan = hủy quét

linux.window.takeoutphotos.action.chooseanotherfolder = chọn thư mục khác…

linux.window.takeoutphotos.action.choosearchives = chọn phần tệp nén…

linux.window.takeoutphotos.action.chooseexporttoresume = chọn bản xuất để tiếp tục…

linux.window.takeoutphotos.action.choosefolder = chọn thư mục đã giải nén…

linux.window.takeoutphotos.action.close = đóng

linux.window.takeoutphotos.action.dismiss = bỏ qua

linux.window.takeoutphotos.action.done = xong

linux.window.takeoutphotos.action.locateexport = tìm bản xuất…

linux.window.takeoutphotos.action.openreview = xem lại trong nhật ký của bạn

linux.window.takeoutphotos.action.openupdates = mở mục cập nhật

linux.window.takeoutphotos.action.remove = gỡ

linux.window.takeoutphotos.action.removea11y = gỡ { $name } khỏi lựa chọn

linux.window.takeoutphotos.action.rescantoresume = quét lại để tiếp tục

linux.window.takeoutphotos.action.scanagain = quét lại

linux.window.takeoutphotos.action.scanexport = quét bản xuất

linux.window.takeoutphotos.action.startfreshscan = quét lại từ đầu

linux.window.takeoutphotos.action.stophere = dừng tại đây

linux.window.takeoutphotos.action.tryagain = thử lại

linux.window.takeoutphotos.action.viewinjournal = xem trong nhật ký của bạn

linux.window.takeoutphotos.availability.featuredisabled = tính năng quét ảnh Google Takeout chưa sẵn sàng trong bản dựng này. bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

linux.window.takeoutphotos.availability.markunconfirmed = xác nhận dấu nhận biết của nhật ký trước khi quét bản xuất Google Takeout. chưa có gì đi vào nhật ký của bạn cho đến khi bạn xác nhận.

linux.window.takeoutphotos.availability.offline = hiện không kết nối được tới nhật ký của bạn. ứng dụng solstone cần nhật ký để chọn những ảnh đáng nhớ sẽ đưa vào. thử lại khi đã kết nối.

linux.window.takeoutphotos.availability.serviceunavailable = hiện không dùng được tính năng quét ảnh Google Takeout. bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

linux.window.takeoutphotos.availability.unpaired = kết nối nhật ký để nhập ảnh Google Takeout. nhật ký của bạn sẽ chọn những ảnh đáng nhớ để đưa vào.

linux.window.takeoutphotos.cancelconfirm.heading = dừng đưa ảnh vào?

linux.window.takeoutphotos.cancelconfirm.keepgoing = tiếp tục

linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
   *[other] { $display } ảnh đã khớp với ảnh có sẵn trong nhật ký của bạn và vẫn giữ liên kết.
}

linux.window.takeoutphotos.cancelconfirm.received = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn và vẫn ở đó; bạn có thể xem lại bản nhập này hoặc xóa từng ảnh trong nhật ký.
}

linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
   *[other] { $display } ảnh còn lại sẽ không được đưa vào.
}

linux.window.takeoutphotos.cancelconfirm.stop = dừng đưa ảnh vào

linux.window.takeoutphotos.cancelconfirm.untouched = bản xuất của bạn vẫn nguyên vẹn.

linux.window.takeoutphotos.cancelled.bodynone = chưa có gì được thêm vào nhật ký của bạn. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.cancelled.heading = đã hủy nhập

linux.window.takeoutphotos.cancelled.nomore = sẽ không đưa thêm ảnh nào vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.cancelled.received = { $count ->
   *[other] { $display } ảnh đã đến vẫn ở trong nhật ký của bạn.
}

linux.window.takeoutphotos.cancelled.stoppedheading = đã dừng nhập

linux.window.takeoutphotos.completed.availability = { $count ->
   *[other] ảnh mà nhật ký giữ sẽ hiện vào đúng ngày sau khi nhật ký mô tả xong.
}

linux.window.takeoutphotos.completed.localdups = { $count ->
   *[other] đã gộp { $display } bản trùng bên trong bản xuất này ngay trên máy.
}

linux.window.takeoutphotos.completed.maincopyplain = bản xuất của bạn vẫn ở nguyên chỗ cũ làm bản chính.

linux.window.takeoutphotos.completed.maincopyreceived = bản xuất của bạn vẫn ở nguyên chỗ cũ làm bản chính. bạn có thể xem lại bản nhập này hoặc xóa từng ảnh trong nhật ký của bạn.

linux.window.takeoutphotos.completed.matched.allbody = { $count ->
   *[other] cả { $display } ảnh đã chọn đều khớp với ảnh có sẵn trong nhật ký của bạn và đã liên kết mà không thêm bản sao khác.
}

linux.window.takeoutphotos.completed.matched.heading = ảnh Google Takeout đã khớp

linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
   *[other] { $display } ảnh đã chọn khớp với ảnh có sẵn trong nhật ký của bạn và đã liên kết mà không thêm bản sao khác.
}

linux.window.takeoutphotos.completed.otherleftout = { $count ->
   *[other] { $display } ảnh đã chọn khác trước đây đã không được đưa vào nhật ký của bạn và vẫn giữ ở ngoài.
}

linux.window.takeoutphotos.completed.othermatched = { $count ->
   *[other] { $display } ảnh đã chọn khác khớp với ảnh có sẵn trong nhật ký của bạn và đã liên kết mà không thêm bản sao khác.
}

linux.window.takeoutphotos.completed.othersuppressed = { $count ->
   *[other] { $display } ảnh đã chọn khác trước đây đã gỡ khỏi nhật ký của bạn và vẫn giữ ở ngoài.
}

linux.window.takeoutphotos.completed.received.heading = đã nhận ảnh Google Takeout

linux.window.takeoutphotos.completed.received.plain = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn.
}

linux.window.takeoutphotos.completed.received.single = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn ({ $date }).
}

linux.window.takeoutphotos.completed.received.span = { $display } ảnh đã đến nhật ký của bạn ({ $earliest } đến { $latest }).

linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
   *[other] cả { $display } ảnh đã chọn trước đây đều đã không được đưa vào nhật ký của bạn và vẫn giữ ở ngoài.
}

linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
   *[other] cả { $display } ảnh đã chọn trước đây đều đã gỡ khỏi nhật ký của bạn và vẫn giữ ở ngoài.
}

linux.window.takeoutphotos.completed.stayedout.heading = không thêm ảnh mới nào

linux.window.takeoutphotos.destination = đích

linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
   *[other] { $display } mục trước đây đã không được đưa vào nhật ký của bạn (vẫn giữ ở ngoài)
}

linux.window.takeoutphotos.details.linked = { $count ->
   *[other] { $display } mục khớp với mục đã có trong nhật ký của bạn (đã liên kết)
}

linux.window.takeoutphotos.details.localdups = { $count ->
   *[other] đã gộp { $display } bản trùng trong bản xuất
}

linux.window.takeoutphotos.details.otherleftout = { $count ->
   *[other] { $display } mục khác không được đưa vào
}

linux.window.takeoutphotos.details.summary = chi tiết nhập

linux.window.takeoutphotos.details.suppressed = { $count ->
   *[other] { $display } mục trước đây đã gỡ khỏi nhật ký của bạn (vẫn giữ ở ngoài)
}

linux.window.takeoutphotos.details.unreadable = { $count ->
   *[other] đã bỏ qua { $display } mục không đọc được
}

linux.window.takeoutphotos.details.unsupported = { $count ->
   *[other] đã bỏ qua { $display } ảnh có định dạng không được hỗ trợ
}

linux.window.takeoutphotos.discovery.a11y.scanphotos = xem lại và quét ảnh từ { $name }

linux.window.takeoutphotos.discovery.action.scanphotos = quét ảnh…

linux.window.takeoutphotos.discovery.guarantee = quét tại chỗ. không sao chép toàn bộ tệp nén, chỉ ảnh đáng nhớ đi vào, và bản xuất của bạn vẫn là bản chính.

linux.window.takeoutphotos.discovery.kindphotos = có thể là bản xuất Google Photos

linux.window.takeoutphotos.discovery.kindphotosmixedexport = có thể là bản xuất Google Photos · bản xuất hỗn hợp

linux.window.takeoutphotos.discovery.kindphotosmixedzip = có thể là bản xuất Google Photos · ZIP hỗn hợp

linux.window.takeoutphotos.discovery.mixedcaveat = các sản phẩm Google Takeout khác trong bản xuất này không được nhập tại đây. để đưa sản phẩm Google Takeout được hỗ trợ khác vào, hãy yêu cầu bản xuất riêng không gồm Google Photos.

linux.window.takeoutphotos.discovery.reasonphotos = danh sách ZIP khớp với Google Photos.

linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
   *[other] danh sách ZIP khớp với Google Photos qua { $display } phần.
}

linux.window.takeoutphotos.empty.noeligible.body = ứng dụng solstone không tìm thấy ảnh JPEG hoặc PNG phù hợp nào để kiểm tra trong bản xuất này. bản xuất của bạn vẫn nguyên vẹn.

linux.window.takeoutphotos.empty.noeligible.heading = không có ảnh phù hợp để kiểm tra

linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
   *[other] không có ảnh đáng nhớ nào trong { $display } ảnh đã kiểm tra. bản xuất của bạn vẫn nguyên vẹn.
}

linux.window.takeoutphotos.empty.nomemorable.heading = không có ảnh đáng nhớ để đưa vào

linux.window.takeoutphotos.empty.nophotos.body = ứng dụng solstone không tìm thấy tệp ảnh nào để kiểm tra trong bản xuất này. bản xuất của bạn vẫn nguyên vẹn.

linux.window.takeoutphotos.empty.nophotos.heading = không tìm thấy ảnh để kiểm tra

linux.window.takeoutphotos.failed.archive.body = một hoặc nhiều phần tệp nén có vẻ bị hỏng hoặc chưa đầy đủ. tải lại phần đó hoặc yêu cầu bản xuất mới từ Google Takeout, rồi thử lại. chưa có gì bị sao chép.

linux.window.takeoutphotos.failed.archive.bodypartial = một hoặc nhiều phần tệp nén có vẻ bị hỏng hoặc chưa đầy đủ. tải lại phần đó hoặc yêu cầu bản xuất mới từ Google Takeout, rồi quét lại để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.failed.archive.heading = không đọc được tệp nén này

linux.window.takeoutphotos.failed.encrypted.body = ứng dụng solstone không quét được tệp nén có mật khẩu. giải nén trước rồi chọn thư mục đó. chưa có gì bị sao chép.

linux.window.takeoutphotos.failed.encrypted.heading = không đọc được tệp nén bị mã hóa

linux.window.takeoutphotos.failed.folder.body = ứng dụng solstone không đọc xong được thư mục này. kiểm tra xem thư mục có chứa tệp trên máy đọc được, không có lối tắt, bí danh hay tệp giữ chỗ chỉ có trên đám mây, rồi thử lại. chưa có gì bị sao chép.

linux.window.takeoutphotos.failed.folder.bodypartial = ứng dụng solstone không đọc xong được thư mục này. kiểm tra xem thư mục có chứa tệp trên máy đọc được, không có lối tắt, bí danh hay tệp giữ chỗ chỉ có trên đám mây, rồi quét lại để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.failed.folder.heading = không đọc được thư mục bản xuất này

linux.window.takeoutphotos.failed.generic.body = đã xảy ra sự cố trước khi nhập xong. bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

linux.window.takeoutphotos.failed.generic.bodypartial = đã xảy ra sự cố trước khi nhập xong. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.failed.generic.heading = không hoàn tất được việc nhập ảnh Google Takeout

linux.window.takeoutphotos.failed.limit.body = bản xuất này có nhiều tệp hoặc dữ liệu hơn mức một lần nhập tại chỗ có thể chứa. yêu cầu bản xuất đầy đủ nhỏ hơn từ Google Takeout thay vì bỏ bớt phần đã đánh số. chưa có gì bị sao chép.

linux.window.takeoutphotos.failed.limit.bodypartial = bản xuất này vượt quá giới hạn cho một lần nhập tại chỗ. yêu cầu bản xuất đầy đủ nhỏ hơn từ Google Takeout thay vì bỏ bớt phần đã đánh số. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.failed.limit.heading = bản xuất quá lớn để nhập một lần

linux.window.takeoutphotos.failed.limittgz.body = bản xuất TGZ này vượt quá giới hạn cho một lần nhập TGZ. giải nén trước rồi chọn thư mục, hoặc yêu cầu tệp ZIP hay bản xuất đầy đủ nhỏ hơn từ Google Takeout. chưa có gì bị sao chép.

linux.window.takeoutphotos.failed.limittgz.bodypartial = bản xuất TGZ này vượt quá giới hạn cho một lần nhập TGZ. giải nén trước rồi chọn thư mục, hoặc yêu cầu tệp ZIP hay bản xuất đầy đủ nhỏ hơn từ Google Takeout để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.failed.limittgz.heading = bản xuất quá lớn để nhập TGZ

linux.window.takeoutphotos.failed.space.body = giải phóng dung lượng nơi đặt nhật ký của bạn, rồi bắt đầu lại. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.failed.space.bodypartial = giải phóng dung lượng nơi đặt nhật ký của bạn, rồi quét lại bản xuất chưa thay đổi để đưa phần còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.failed.space.heading = không đủ dung lượng cho nhật ký của bạn

linux.window.takeoutphotos.heading = ảnh Google Takeout

linux.window.takeoutphotos.how.b1 = ứng dụng solstone đọc ngay trên máy ngày chụp, vị trí, mục yêu thích và việc mục đó là ảnh chụp màn hình, ảnh được chia sẻ hay trong thùng rác từ các phần ZIP, TGZ hoặc thư mục bản xuất đã giải nén.

linux.window.takeoutphotos.how.b2 = nhật ký của bạn chỉ dựa vào các thông tin chi tiết đó để chọn ảnh đáng nhớ thuộc về từng ngày; đường dẫn tệp, tên tệp, tên album và danh sách người vẫn ở trên máy tính này.

linux.window.takeoutphotos.how.b3 = chưa có hình ảnh nào đi vào nhật ký cho đến khi bạn xác nhận, và sau đó chỉ bản sao nhỏ của ảnh được chọn mới đi vào.

linux.window.takeoutphotos.how.b4 = ảnh được chia sẻ vẫn giữ ở ngoài trừ khi bạn đã đánh dấu yêu thích.

linux.window.takeoutphotos.how.b5 = phiên bản này đọc ảnh JPEG và PNG; video được bỏ qua, các định dạng ảnh khác như HEIC được bỏ qua và được đếm.

linux.window.takeoutphotos.how.b6 = tệp nén TGZ cần đọc qua lần thứ hai trên máy cho các ảnh đã chọn sau khi bạn xác nhận.

linux.window.takeoutphotos.how.b7 = tệp giữ chỗ chỉ có trên đám mây sẽ không tải xuống, và thao tác này không bao giờ đăng nhập Google hay tự kiểm tra lại bản xuất của bạn.

linux.window.takeoutphotos.how.trigger = cách quét hoạt động

linux.window.takeoutphotos.interrupted.changedheading = đã tạm dừng · bản xuất đã thay đổi

linux.window.takeoutphotos.interrupted.changedscanbody = vì bản xuất đã thay đổi trong lúc quét nên hãy quét lại từ đầu. chưa có gì đi vào nhật ký của bạn.

linux.window.takeoutphotos.interrupted.changedtransferbody = vì bản xuất đã thay đổi kể từ lúc quét nên hãy quét lại từ đầu để đưa nốt ảnh còn lại vào.

linux.window.takeoutphotos.interrupted.errorbodyinplace = có gì đó đã làm gián đoạn bản nhập trước khi xong. quét lại bản xuất chưa thay đổi và xác nhận lại để đưa nốt ảnh còn lại vào.

linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } quét lại bản xuất chưa thay đổi và xác nhận lại để đưa nốt ảnh còn lại vào.

linux.window.takeoutphotos.interrupted.errorbodyrechoose = có gì đó đã làm gián đoạn bản nhập trước khi xong. chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa nốt ảnh còn lại vào.

linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa nốt ảnh còn lại vào.

linux.window.takeoutphotos.interrupted.missingbody = kết nối lại ổ đĩa hoặc tìm bản xuất chưa thay đổi để quét lại và đưa nốt phần còn lại vào.

linux.window.takeoutphotos.interrupted.missingheading = không tiếp tục được · không tìm thấy bản xuất

linux.window.takeoutphotos.interrupted.offlineautobody = sẽ tự động tiếp tục nếu nhật ký kết nối lại trước khi lượt này hết hạn; nếu không, bạn có thể quét lại bản xuất chưa thay đổi để hoàn tất.

linux.window.takeoutphotos.interrupted.offlineautoheading = đã tạm dừng · đang chờ nhật ký của bạn

linux.window.takeoutphotos.interrupted.offlinemanualheading = đã tạm dừng · không kết nối được tới nhật ký

linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = không kết nối được tới nhật ký của bạn. khi kết nối lại, quét lại bản xuất chưa thay đổi và xác nhận lại để đưa nốt ảnh còn lại vào.

linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = không kết nối được tới nhật ký của bạn. khi kết nối lại, chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa nốt ảnh còn lại vào.

linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
   *[other] còn { $display } ảnh chưa đưa vào. quét lại bản xuất chưa thay đổi và xác nhận lại để đưa phần còn lại vào.
}

linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
   *[other] còn { $display } ảnh chưa đưa vào. chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa phần còn lại vào.
}

linux.window.takeoutphotos.interrupted.restartbodyunknown = bản nhập trước chưa xong. chọn lại bản xuất chưa thay đổi để quét lại và xác nhận đưa nốt ảnh còn lại vào.

linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
   *[other] đã tạm dừng nhập ở { $doneDisplay }/{ $totalDisplay } ảnh đã chọn
}

linux.window.takeoutphotos.interrupted.restartheadingplain = đã tạm dừng nhập

linux.window.takeoutphotos.interrupted.scanbody = chưa có gì đi vào nhật ký của bạn. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.interrupted.scanheading = quét không hoàn tất

linux.window.takeoutphotos.issue.cloud.body = ứng dụng solstone không mở tệp giữ chỗ chỉ có trên đám mây để không tự tải xuống. tải toàn bộ bản xuất về máy trước rồi chọn lại.

linux.window.takeoutphotos.issue.cloud.heading = { $count ->
   *[other] { $display } tệp chưa tải xuống máy tính này
}

linux.window.takeoutphotos.issue.gap.bodyplural = Google Takeout có thể đặt ảnh trong một phần và tệp ngày của ảnh trong phần khác. thêm phần { $missing } trước khi quét để ảnh khớp với tệp ngày qua các phần.

linux.window.takeoutphotos.issue.gap.bodysingular = Google Takeout có thể đặt ảnh trong một phần và tệp ngày của ảnh trong phần khác. thêm phần { $missing } trước khi quét để ảnh khớp với tệp ngày qua các phần.

linux.window.takeoutphotos.issue.gap.headingplural = thiếu phần { $missing }

linux.window.takeoutphotos.issue.gap.headingsingular = thiếu phần { $missing }

linux.window.takeoutphotos.issue.location.body = chọn tệp hoặc thư mục trên ổ đĩa của máy, không chọn lối tắt, bí danh hay thư mục mạng. chưa có gì bị sao chép.

linux.window.takeoutphotos.issue.location.heading = vị trí bản xuất không được hỗ trợ

linux.window.takeoutphotos.issue.mixed.body = chọn các phần ZIP hoặc TGZ khác nhau, có đánh số, từ cùng một bản xuất Google Takeout.

linux.window.takeoutphotos.issue.mixed.heading = không thể quét chung các phần này

linux.window.takeoutphotos.issue.notphotos.body = ứng dụng solstone không tìm thấy bản xuất Google Photos nào trong mục bạn đã chọn. tệp của bạn vẫn nguyên vẹn.

linux.window.takeoutphotos.issue.notphotos.bodysuggested = mục này trông giống { $kind } hơn là Google Photos. hãy chọn mục đó bằng "chọn tệp…".

linux.window.takeoutphotos.issue.notphotos.heading = không tìm thấy Google Photos ở đây

linux.window.takeoutphotos.issue.pickerlimit.body = bạn có thể chọn tối đa 128 phần tệp nén mỗi lần nên lựa chọn này đã bị xóa, kể cả các phần đã chọn trước đó. chọn lại tất cả phần theo từng lô tối đa 128 phần bằng "thêm phần khác…" trước khi bắt đầu một lần quét duy nhất. giới hạn này không có nghĩa là bạn cần bản xuất mới, và các bản nhập trước cùng bản nhập đang tạm dừng vẫn nguyên vẹn.

linux.window.takeoutphotos.issue.pickerlimit.heading = chọn quá nhiều phần tệp nén cùng lúc

linux.window.takeoutphotos.issue.unreadable.body = ứng dụng solstone không mở được bản xuất trên máy này. kiểm tra xem các tệp có đọc được trên ổ đĩa của máy không rồi thử lại. chưa có gì bị sao chép.

linux.window.takeoutphotos.issue.unreadable.heading = không đọc được mục bạn chọn

linux.window.takeoutphotos.picker.helper = chọn tất cả phần ZIP hoặc TGZ từ cùng một bản xuất, hoặc chọn thư mục Google Takeout đã giải nén.

linux.window.takeoutphotos.preparing.archives = { $count ->
   *[other] đã chọn { $display } phần tệp nén ({ $size })
}

linux.window.takeoutphotos.preparing.folder = thư mục bản xuất đã giải nén: { $folder }

linux.window.takeoutphotos.preparing.tgznote = các phần TGZ được đọc thẳng từ đầu đến cuối, nên bước quét và bước đưa ảnh đã chọn vào đều đọc tệp nén một lần trên máy.

linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
   *[other] đã chọn phần { $parts }. Google Takeout không cho biết bản xuất có bao nhiêu phần nên hãy thêm các phần còn lại trước khi quét.
}

linux.window.takeoutphotos.prescan.disclosure = bản xuất của bạn vẫn ở nguyên chỗ cũ và là bản chính. ứng dụng solstone không bao giờ sao chép toàn bộ tệp nén, và chỉ ảnh đáng nhớ đi vào dưới dạng bản sao nhỏ. bản xuất lớn có thể mất một lúc để đọc trên máy.

linux.window.takeoutphotos.recap.leftout = { $count ->
   *[other] { $display } ảnh đã chọn trước đây đã không được đưa vào nhật ký của bạn và vẫn giữ ở ngoài.
}

linux.window.takeoutphotos.recap.matched = { $count ->
   *[other] { $display } ảnh đã chọn khớp với ảnh có sẵn trong nhật ký của bạn và vẫn giữ liên kết.
}

linux.window.takeoutphotos.recap.none = chưa có ảnh mới nào đến.

linux.window.takeoutphotos.recap.received = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn và vẫn ở đó.
}

linux.window.takeoutphotos.recap.suppressed = { $count ->
   *[other] { $display } ảnh đã chọn trước đây đã gỡ khỏi nhật ký của bạn và vẫn giữ ở ngoài.
}

linux.window.takeoutphotos.review.body = đã quét xong. xem lại ảnh đã chọn, khoảng ngày và chi tiết trong nhật ký của bạn trước khi đưa bất cứ gì vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.review.bodyresuming = đã quét lại xong bản xuất chưa thay đổi của bạn. xác nhận trong nhật ký của bạn để đưa nốt ảnh còn lại vào. bản xuất của bạn vẫn ở nguyên chỗ cũ.

linux.window.takeoutphotos.review.heading = sẵn sàng để xem lại trong nhật ký của bạn

linux.window.takeoutphotos.review.headingresuming = sẵn sàng để xác nhận trong nhật ký của bạn

linux.window.takeoutphotos.scan.localdetail = đang đọc thông tin chi tiết ảnh và khớp ngày trên máy. chưa đưa ảnh nào vào.

linux.window.takeoutphotos.scan.localheading = đang quét bản xuất của bạn tại chỗ…

linux.window.takeoutphotos.scan.partcounter = phần { $done }/{ $total }

linux.window.takeoutphotos.scan.photoschecked = { $count ->
   *[other] đã kiểm tra { $display } ảnh
}

linux.window.takeoutphotos.scan.photosfound = { $count ->
   *[other] tìm thấy { $display } ảnh
}

linux.window.takeoutphotos.scan.selectingdetail = nhật ký của bạn đang chọn ảnh thuộc về từng ngày từ các thông tin chi tiết đó. chưa đưa ảnh nào vào.

linux.window.takeoutphotos.scan.selectingheading = đang chọn ảnh đáng nhớ cùng nhật ký của bạn…

linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
   *[other] đã bỏ qua { $display } mục không đọc được
}

linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
   *[other] đã bỏ qua { $display } ảnh có định dạng không được hỗ trợ
}

linux.window.takeoutphotos.tile.attention = ảnh Google Takeout · mở mục nhập để xem lý do

linux.window.takeoutphotos.tile.paused = ảnh Google Takeout

linux.window.takeoutphotos.tile.review = xem lại ảnh Google Takeout

linux.window.takeoutphotos.tile.scanning = ảnh Google Takeout

linux.window.takeoutphotos.tile.scanningword = đang quét

linux.window.takeoutphotos.tile.sending = { $count ->
   *[other] { $doneDisplay }/{ $totalDisplay } ảnh Google Takeout
}

linux.window.takeoutphotos.transfer.arrived = { $count ->
   *[other] { $display } ảnh đã đến nhật ký của bạn.
}

linux.window.takeoutphotos.transfer.availability = ảnh mà nhật ký giữ sẽ hiện vào đúng ngày sau khi nhật ký mô tả xong.

linux.window.takeoutphotos.transfer.heading = đang đưa ảnh đã chọn vào…

linux.window.takeoutphotos.transfer.linked = { $count ->
   *[other] { $display } ảnh khớp với ảnh có sẵn trong nhật ký của bạn và đã liên kết mà không thêm bản sao khác.
}

linux.window.takeoutphotos.transfer.progressarrived = { $count ->
   *[other] { $doneDisplay }/{ $totalDisplay } ảnh đã đến nhật ký của bạn
}

linux.window.takeoutphotos.transfer.progressfinished = { $count ->
   *[other] { $doneDisplay }/{ $totalDisplay } ảnh đã chọn đã xong
}

linux.window.takeoutphotos.transfer.tgznote = đang đọc ảnh đã chọn từ tệp nén TGZ trên máy.

linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
   *[other] đã bỏ qua { $display } mục không đọc được trong lúc quét.
}

linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
   *[other] { $display } ảnh có định dạng không được hỗ trợ đã được bỏ qua trong lúc quét.
}

linux.window.takeoutphotos.unsupported.body = nhật ký của bạn cần cập nhật để chọn ảnh từ lần quét Google Takeout tại chỗ. bản xuất của bạn vẫn ở nguyên chỗ cũ và không bị sao chép.

linux.window.takeoutphotos.unsupported.heading = cập nhật nhật ký để nhập ảnh Google Takeout

linux.window.technicaldetails = chi tiết kỹ thuật

linux.window.terminal = terminal


linux.window.terminalrestarting = việc tiếp nhận terminal không duy trì được. chọn thử lại.

linux.window.terminaltmuxmissing = không tìm thấy { $literal1 } trên máy tính này. cài { $literal1 }, rồi chọn thử lại.

linux.window.terminalwaitinglegacy = solstone cho { $literal1 } vẫn còn cài trên máy. chạy { $literal2 } terminal on trong terminal để chuyển sang.

linux.window.thecopyisalreadygonesothis = bản sao không còn nên thao tác này chỉ gỡ khỏi đây.

linux.window.thiscomputer = máy tính này

linux.window.thisremovesthecopyonthisdevice = thao tác này gỡ bản sao trên thiết bị này. nhật ký của bạn vẫn có thể đưa vào bản sao đã có.

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = thao tác này gỡ bản sao trên thiết bị này nên bản sao sẽ không đến nhật ký của bạn.

linux.window.trying = đang thử…

linux.window.trynow = thử ngay

linux.window.updates = cập nhật

linux.window.whatiswaiting = những gì đang chờ

linux.window.wontstartatlogin = ứng dụng solstone sẽ không khởi chạy khi bạn đăng nhập vào máy tính này. khi chưa chạy, ứng dụng không nhận gì, kể cả terminal.

linux.window.yourjournal = nhật ký của bạn

linux.window.yourjournal.vc43fd4d5 = nhật ký · của bạn

linux.windows.approve = xin phê duyệt

linux.windows.blocked = ứng dụng không khởi động được sandbox giữ nội dung web tách riêng khỏi phần còn lại của ứng dụng. trong ứng dụng solstone, mở "nhật ký của bạn" và chọn "kiểm tra trạng thái" để xem các tùy chọn.

linux.windows.cancelled = đã hủy thiết lập. bạn có thể thử lại tại đây sau.

linux.windows.cantopen = cửa sổ journal, glow và ô hiện không mở được.

linux.windows.checking = đang kiểm tra các cửa sổ…

linux.windows.damaged = ứng dụng không xác minh được tệp thiết lập. cập nhật ứng dụng solstone rồi thử lại. xem trợ giúp tại support.solstone.app.

linux.windows.failed = ứng dụng không hoàn tất được thiết lập. chọn "kiểm tra trạng thái" để thử lại. xem trợ giúp tại support.solstone.app.

linux.windows.fix = để sửa, chạy lệnh này trong terminal:

linux.windows.glowandtiles = glow và ô hiện không mở được.

linux.windows.incomplete = thiết lập cho tài khoản đăng nhập linux của bạn không hoàn tất. chọn "kiểm tra trạng thái" để thử lại.

linux.windows.inlineall = cửa sổ journal, glow và ô hiện không mở được.

linux.windows.inlinejournal = nhật ký của bạn hiện không mở được trong cửa sổ riêng.

linux.windows.journalonly = nhật ký của bạn hiện không mở được trong cửa sổ riêng.

linux.windows.missing = thiếu trên máy tính này: { $names }

linux.windows.missingtools = máy tính này thiếu một thành phần ứng dụng cần để thiết lập. nhờ quản trị viên giúp. xem chi tiết tại support.solstone.app.

linux.windows.newer = máy tính này có phiên bản dịch vụ cửa sổ mới hơn. cập nhật ứng dụng solstone, rồi chọn "kiểm tra trạng thái".

linux.windows.noadmin = linux không xin được phê duyệt. nhờ quản trị viên giúp, rồi thử lại tại đây.

linux.windows.notice = glow và ô hiện không mở được. mở "nhật ký của bạn" trong ứng dụng solstone hoặc chạy { $command } trong terminal để xem chi tiết.

linux.windows.offer = máy tính này cần quyền để giữ nội dung web tách riêng khỏi phần còn lại của ứng dụng. bạn vẫn có thể dùng ứng dụng và mở nhật ký của bạn trong trình duyệt.

linux.windows.options = thiết lập cửa sổ

linux.windows.pending = đang chờ linux thiết lập xong…

linux.windows.permission = quản trị viên có thể cho phép ứng dụng khởi động an toàn các cửa sổ này cho tài khoản đăng nhập linux của bạn. linux sẽ hỏi phê duyệt để chạy dpkg. thao tác này cài một dịch vụ hệ thống kiểm tra các tệp ứng dụng đã ký khi cửa sổ cần.

linux.windows.ready = các cửa sổ đã qua kiểm tra. chọn "mở nhật ký của bạn" hoặc thử lại glow hay ô của bạn.

linux.windows.remove = quản trị viên có thể gỡ solstone-window-service. thao tác này đóng các cửa sổ dùng dịch vụ đó cho mọi người trên máy tính này.

linux.windows.servicefailed = dịch vụ khởi động các cửa sổ này không qua kiểm tra. chọn "kiểm tra trạng thái" để thử lại. xem trợ giúp tại support.solstone.app.

linux.windows.unavailable = ứng dụng hiện không thiết lập được các cửa sổ này trên máy tính này. bạn vẫn dùng được nhật ký của bạn trong trình duyệt. xem trợ giúp tại support.solstone.app.

linux.windows.unknownpackage = để sửa, dùng trình quản lý gói để cài các gói chứa phần còn thiếu.

linux.windows.updates = ứng dụng vẫn ở trong thư mục chính của bạn. các bản cập nhật thông thường sẽ không hỏi lại.

linux.windows.waiting = đang kiểm tra xem các cửa sổ này cần gì…

linux.local.home = cho ký ức của bạn một mái nhà

linux.local.homeconnected = nhật ký của bạn đã kết nối

linux.local.homefilling = ký ức của bạn đang vào nhật ký

linux.local.homeinvite = bật một nguồn lúc nào cũng được. những gì đi vào sẽ chờ trên thiết bị này cho đến khi bạn kết nối nhật ký.

linux.local.homeleft = { $count ->
   *[other] còn { $formatted } mục chưa vào nhật ký
}

linux.local.homewaiting = { $count ->
   *[other] { $formatted } ký ức đang chờ nhật ký của bạn
}

linux.local.homewaitingline = khi nhật ký của bạn đã kết nối, những gì đang chờ sẽ đi vào.

linux.window.takeoutphotos.setupabove = kết nối nhật ký của bạn trong mục "tìm bản xuất" ở trên để quét ảnh Google Takeout.

linux.window.terminalbreath = ứng dụng solstone chỉ nhận các phiên { $literal1 } của bạn trên máy tính này, gồm cả những phiên bạn dùng qua { $literal2 }. mọi thứ ứng dụng nhận từ các phiên đó đều đi vào nhật ký của bạn.

linux.window.nothingwaitingtosync = chưa có gì chờ đồng bộ
