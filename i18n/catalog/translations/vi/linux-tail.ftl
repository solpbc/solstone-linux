linux.cli.agreewithoutbeingasked = đồng ý mà không hỏi lại

linux.cli.anothercopyofthesolstoneappisalreadyrunning = một bản khác của ứng dụng solstone đang chạy cho tài khoản đăng nhập này nên bản này không khởi chạy. dừng bản kia rồi thử lại.

linux.cli.autofailed = ứng dụng không xác nhận được cài đặt cập nhật tự động. đăng nhập vào màn hình nền và chạy solstone-linux update --automatic status. xem trợ giúp tại support.solstone.app.

linux.cli.autoinactive = cập nhật tự động đang bật, nhưng chưa đặt lịch kiểm tra hàng ngày. để thiết lập lại, chạy solstone-linux update --automatic on trong terminal.

linux.cli.automatic = kiểm tra hoặc thay đổi cập nhật tự động cho ứng dụng cài riêng

linux.cli.autooff = cập nhật tự động đang tắt. để bật, chạy solstone-linux update --automatic on trong terminal.

linux.cli.autoon = cập nhật tự động đang bật. ứng dụng kiểm tra mỗi ngày một lần. để tắt, chạy solstone-linux update --automatic off trong terminal.

linux.cli.autopaused = cập nhật tự động đã tạm dừng sau hai lần thử không được. để tiếp tục kiểm tra hàng ngày, chạy solstone-linux update --automatic on trong terminal.

linux.cli.autounavailable = lệnh này dùng khi trình cài đặt solstone chỉ cài ứng dụng trong thư mục chính của bạn. nếu trình cài đặt cũng đã thiết lập nhật ký, chạy solstone update --automatic status.

linux.cli.browserendpointisnottrusted = điểm cuối của trình duyệt không được tin cậy

linux.cli.cachedays = { $count ->
   *[other] trong { $count } ngày
}

linux.cli.cachesegments = { $count ->
   *[other] { $count } đoạn
}

linux.cli.cachesummary = { $ws1 }{ $segments } { $days }, { $size } MB

linux.cli.cachex = bộ nhớ đệm:{ $ws1 }{ $value1 }

linux.cli.cachexnotcreatedyet = bộ nhớ đệm:{ $ws1 }{ $value1 } (chưa tạo)

linux.cli.commandoutputexceededitsbound = đầu ra của lệnh vượt quá giới hạn

linux.cli.commandtimedout = lệnh đã hết thời gian chờ

linux.cli.configupdateerrorx = lỗi cập nhật cấu hình: { $error }

linux.cli.configx = cấu hình: { $value1 }

linux.cli.confirmyourjournalsmarkexitcodes0pairedand = xác nhận dấu nhận biết của nhật ký.{ $ws1 }Mã thoát:{ $ws2 }0{ $ws3 }đã ghép nối và xác nhận, hoặc đã xác nhận rồi{ $ws4 }1{ $ws5 }chưa ghép nối, không thay đổi gì, hoặc không có terminal{ $ws6 }2{ $ws7 }lỗi cách dùng{ $ws8 }5{ $ws9 }đang giữ lại

linux.cli.couldnotdiscardthebrowserpagesx = không bỏ được các trang trình duyệt: { $error }

linux.cli.couldnotstartx = không khởi chạy được: { $error }

linux.cli.couldntkeepthatlinkforthe = không giữ được liên kết đó cho cửa sổ: { $error }

linux.cli.credentialabsent = thiếu thông tin xác thực

linux.cli.discardfailed = không bỏ được

linux.cli.discardreplytoolarge = phản hồi bỏ dữ liệu quá lớn

linux.cli.discardwaitingbrowserpages = bỏ các trang trình duyệt đang chờ

linux.cli.drawcursor = hiện con trỏ chuột

linux.cli.editsettings = sửa cài đặt

linux.cli.enterapositiveinteger = nhập một số nguyên dương.

linux.cli.enteryorn = nhập { $literal1 } hoặc { $literal2 }.

linux.cli.erroreditingsettingsx = lỗi khi sửa cài đặt: { $error }

linux.cli.errorx = lỗi: { $error }

linux.cli.howmanyminutestopausefordefaultuntilyouresu = số phút tạm dừng (mặc định: cho đến khi tiếp tục)

linux.cli.incompletesegments = { $count ->
   *[other] { $ws1 }{ $count } đoạn chưa hoàn tất
}

linux.cli.installgnomeandkwinactivityhelperassets = cài tệp trình trợ giúp hoạt động cho { $command1 } và { $command2 }

linux.cli.installsystemduserservice = cài dịch vụ systemd của người dùng

linux.cli.invaliddiscardreply = phản hồi bỏ dữ liệu không hợp lệ

linux.cli.journalversionx = phiên bản nhật ký: { $version-str }

linux.cli.linkedprivatestateisalreadyinuse = trạng thái nội bộ đã liên kết đang được dùng

linux.cli.missingexecutabledirectory = thiếu thư mục chứa tệp chạy

linux.cli.moveexistingsolstonetmuxinto = chuyển solstone cho { $command0 } hiện có vào ứng dụng này

linux.cli.nosessionbussothereisnodesktoptosetupx = không có session bus nên không có màn hình nền để thiết lập: { $error }

linux.cli.notset = (chưa đặt)

linux.cli.pairthisdevicewithyourjournal = ghép nối thiết bị này với nhật ký của bạn

linux.cli.pairthisdevicewithyourjournalexitcodes0pair = ghép nối thiết bị này với nhật ký của bạn.{ $ws1 }Mã thoát:{ $ws2 }0{ $ws3 }đã ghép nối và xác nhận, hoặc đã xác nhận rồi{ $ws4 }1{ $ws5 }chưa ghép nối, không thay đổi gì, hoặc không có terminal{ $ws6 }2{ $ws7 }lỗi cách dùng{ $ws8 }5{ $ws9 }đang giữ lại

linux.cli.pauseintake = tạm dừng tiếp nhận

linux.cli.resumeintake = tiếp tục tiếp nhận

linux.cli.screenaudiodesktopactivityoff = màn hình, âm thanh và hoạt động trên máy tính: on hoặc off

linux.cli.segmentdurationinsecondsdefault300 = độ dài đoạn tính bằng giây (mặc định: 300)

linux.cli.segmentintervalseconds = khoảng thời gian đoạn (giây)

linux.cli.servicex = { $ws1 }dịch vụ: { $value1 }

linux.cli.settingsboolprompt = { $label } [{ $answer }]:{ $ws1 }

linux.cli.settingsintprompt = { $label } [{ $current }]:{ $ws1 }

linux.cli.settingssavedtox = { $ws1 }đã lưu cài đặt vào { $value1 }

linux.cli.setupappalreadyrunning = không bắt đầu thiết lập được vì ứng dụng solstone đang chạy. dừng ứng dụng solstone trước rồi thử lại. chưa dùng đến dữ liệu nhập nào; trạng thái, cấu hình và trạng thái nội bộ của ứng dụng vẫn giữ nguyên.

linux.cli.setupconfigfailed = không thiết lập được trước khi ghép nối vì ứng dụng solstone không cập nhật được cấu hình một cách an toàn.

linux.cli.setupconnectionfailed = không thiết lập được: ứng dụng solstone không kết nối được tới nhật ký của bạn.

linux.cli.setupfailedx = không thiết lập được: { $error }

linux.cli.setupthegnomepaneliconwherepauseandresumel = thiết lập biểu tượng trên thanh hệ thống của { $command1 }, nơi có nút tạm dừng và tiếp tục

linux.cli.showstatus = xem trạng thái

linux.cli.showwhetherterminaliswhat = cho biết terminal có đang bật không và đang làm gì

linux.cli.showyourappandjournalversions = xem phiên bản ứng dụng và nhật ký

linux.cli.startatlogin = khởi động ứng dụng solstone cùng máy: on hoặc off

linux.cli.startatloginnotinstalled = ứng dụng solstone chưa được thiết lập để chạy trên máy tính này. { $literal1 } sẽ khởi chạy ứng dụng ngay và khi bạn đăng nhập máy tính.

linux.cli.startpaused = khởi động ở trạng thái tạm dừng

linux.cli.startupcouldnotcontinuebecausethesolstoneapp = không thể tiếp tục khởi động vì ứng dụng solstone không xóa được trạng thái đồng bộ của lần chạy trước. kiểm tra xem ứng dụng solstone có ghi được dữ liệu trên máy không, rồi thử lại.

linux.cli.startupcouldnotcontinuebecausethesolstoneapp2 = không thể tiếp tục khởi động vì ứng dụng solstone không chuẩn bị an toàn được dữ liệu trên máy. kiểm tra xem ứng dụng solstone có ghi được dữ liệu trên máy không, rồi thử lại.

linux.cli.streamnamedefaultstohostnamederived = tên luồng dữ liệu (mặc định theo tên máy)

linux.cli.streamx = luồng dữ liệu: { $stream }

linux.cli.terminaloffstatus = terminal: { $command3 } hoặc status

linux.cli.thesetakeeffectthenexttimethesolstoneappsta = các thay đổi này có hiệu lực từ lần khởi chạy tiếp theo của ứng dụng solstone.

linux.cli.thesolstoneappforlinuxtakesinwhatyousharew = ứng dụng solstone cho linux nhận những gì bạn chia sẻ với ứng dụng, và tất cả đi vào nhật ký của bạn. một phần của solstone.

linux.cli.turnterminal = bật terminal

linux.cli.turnterminaloff = tắt terminal

linux.cli.uninstallsystemduserservice = gỡ dịch vụ systemd của người dùng

linux.cli.verifyinstallprerequisites = xác minh điều kiện cài

linux.cli.windowscopeexitedx = phạm vi cửa sổ đã thoát: { $status }

linux.health.idleconfirmingwithyourjournal = đang chờ, đang xác nhận với nhật ký của bạn

linux.health.idleconnected = đang chờ, đã kết nối

linux.health.idleconnecting = đang chờ, đang kết nối

linux.health.idleconnectionunavailableheldonthisdevice = đang chờ, không có kết nối (đang giữ trên thiết bị này)

linux.health.idleconnectionunavailableheldonthisdevice2 = đang chờ, không có kết nối, đang giữ trên thiết bị này

linux.health.idlenostatus = đang chờ, không có trạng thái

linux.health.idleofflineheldonthisdevice = đang chờ, ngoại tuyến (đang giữ trên thiết bị này)

linux.health.idleofflineheldonthisdevice2 = đang chờ, ngoại tuyến, đang giữ trên thiết bị này

linux.health.idlepairagain = đang chờ, ghép nối lại

linux.health.idlepairingnotsaved = đang chờ, chưa lưu ghép nối

linux.health.idlepairingrequired = đang chờ, cần ghép nối

linux.health.idlepairingunsafe = đang chờ, ghép nối không an toàn

linux.health.idlesyncing = đang chờ, đang đồng bộ

linux.health.idlesyncuptodate = đang chờ, đã đồng bộ đầy đủ

linux.health.idleupdaterequired = đang chờ, cần cập nhật

linux.health.journalmark = nhật ký của bạn:{ $ws1 }{ $paired }

linux.health.markclaim = { $spoken }{ $ws1 }({ $claim })

linux.health.markclaimed = tự khai, chưa xác minh

linux.health.n0pending = 0 đang chờ

linux.health.noidentitypresented = không hiển thị danh tính

linux.health.onconfirmingwithyourjournal = đang bật, đang xác nhận với nhật ký của bạn

linux.health.onconnected = đang bật, đã kết nối

linux.health.onconnecting = đang bật, đang kết nối

linux.health.onconnectionunavailableheldonthisdevice = đang bật, không có kết nối (đang giữ trên thiết bị này)

linux.health.onconnectionunavailableheldonthisdevice2 = đang bật, không có kết nối, đang giữ trên thiết bị này

linux.health.onnostatus = đang bật, không có trạng thái

linux.health.onofflineheldonthisdevice = đang bật, ngoại tuyến (đang giữ trên thiết bị này)

linux.health.onofflineheldonthisdevice2 = đang bật, ngoại tuyến, đang giữ trên thiết bị này

linux.health.onpairagain = đang bật, ghép nối lại

linux.health.onpairingnotsaved = đang bật, chưa lưu ghép nối

linux.health.onpairingrequired = đang bật, cần ghép nối

linux.health.onpairingunsafe = đang bật, ghép nối không an toàn

linux.health.onsyncing = đang bật, đang đồng bộ

linux.health.onsyncuptodate = đang bật, đã đồng bộ đầy đủ

linux.health.onupdaterequired = đang bật, cần cập nhật

linux.health.pendingunconfirmed = đang chờ, chưa xác nhận

linux.health.sighting = { $header }:{ $ws1 }nơi đã phản hồi:{ $ws2 }{ $answer }{ $ws3 }{ $paired }{ $footer }

linux.health.syncconfirmingwithyourjournal = đồng bộ: đang xác nhận với nhật ký của bạn

linux.health.syncconnecteduptodate = đồng bộ: đã kết nối; đã đồng bộ đầy đủ

linux.health.syncconnecting = đồng bộ: đang kết nối

linux.health.syncconnectingwaitwhilethisdeviceconnectstoy = đồng bộ: đang kết nối; chờ trong lúc thiết bị này kết nối tới nhật ký của bạn

linux.health.syncconnectionunavailableheldonthisdevice = đồng bộ: không có kết nối; đang giữ trên thiết bị này

linux.health.syncconnectionunavailableheldonthisdevicerest = đồng bộ: không có kết nối; đang giữ trên thiết bị này; khởi động lại ứng dụng solstone; nếu vẫn tiếp diễn, ghép nối lại thiết bị này

linux.health.syncconnectionunavailablerestartthesolstoneapp = đồng bộ: không có kết nối; khởi động lại ứng dụng solstone; nếu vẫn tiếp diễn, ghép nối lại thiết bị này

linux.health.synchealthconnectingwaitwhilethisdeviceconnec = tình trạng đồng bộ: đang kết nối; chờ trong lúc thiết bị này kết nối tới nhật ký của bạn

linux.health.synchealthconnectionunavailablerestartthesolst = tình trạng đồng bộ: không có kết nối; khởi động lại ứng dụng solstone; nếu vẫn tiếp diễn, ghép nối lại thiết bị này

linux.health.synchealthofflineheldonthisdevicewillretry = tình trạng đồng bộ: ngoại tuyến; đang giữ trên thiết bị này; sẽ thử lại

linux.health.synchealthpairingnotsavedfixthisdevicespair = tình trạng đồng bộ: chưa lưu ghép nối; sửa quyền ghép nối của thiết bị này rồi khởi động lại ứng dụng solstone

linux.health.synchealthpairingunsaferepairthisdevicespair = tình trạng đồng bộ: ghép nối không an toàn; sửa ghép nối của thiết bị này rồi khởi động lại ứng dụng solstone

linux.health.synchealthpairthisdevicewithyourjournal = tình trạng đồng bộ: ghép nối thiết bị này với nhật ký của bạn

linux.health.synchealthpairthisdevicewithyourjournalagain = tình trạng đồng bộ: ghép nối lại thiết bị này với nhật ký của bạn

linux.health.synchealthupdaterequiredupdatethesolstoneapp = tình trạng đồng bộ: cần cập nhật; cập nhật ứng dụng solstone

linux.health.synchealthwaiting = trạng thái đồng bộ: đã kết nối; đang chờ đồng bộ

linux.health.synchealthwaitwhilethisdeviceconfirmswithyou = tình trạng đồng bộ: chờ trong lúc thiết bị này xác nhận với nhật ký của bạn

linux.health.synchealthyourjournalisreceivingnotconfirmed = tình trạng đồng bộ: đang đồng bộ; nhật ký của bạn chưa xác nhận

linux.health.syncingfallback = đang đồng bộ…

linux.health.syncnostatus = đồng bộ: không có trạng thái

linux.health.syncnostatusfromthesolstoneapprightnow = đồng bộ: ứng dụng solstone hiện không có trạng thái

linux.health.syncnostatusthesolstoneappisnotrunningorha = đồng bộ: không có trạng thái; ứng dụng solstone chưa chạy hoặc chưa có trạng thái

linux.health.syncofflineheldonthisdevicewillretry = đồng bộ: ngoại tuyến; đang giữ trên thiết bị này; sẽ thử lại

linux.health.syncofflinewillretry = đồng bộ: ngoại tuyến; sẽ thử lại

linux.health.syncpairagain = đồng bộ: ghép nối lại

linux.health.syncpairagainpairthisdevicewithyourjournala = đồng bộ: ghép nối lại; ghép nối lại thiết bị này với nhật ký của bạn

linux.health.syncpairingnotsaved = đồng bộ: chưa lưu ghép nối

linux.health.syncpairingnotsavedfixthisdevicespairingper = đồng bộ: chưa lưu ghép nối; sửa quyền ghép nối của thiết bị này rồi khởi động lại ứng dụng solstone

linux.health.syncpairingrequired = đồng bộ: cần ghép nối

linux.health.syncpairingrequiredpairthisdevicewithyourjou = đồng bộ: cần ghép nối; ghép nối thiết bị này với nhật ký của bạn

linux.health.syncpairingunsafe = đồng bộ: ghép nối không an toàn

linux.health.syncpairingunsaferepairthisdevicespairingand = đồng bộ: ghép nối không an toàn; sửa ghép nối của thiết bị này rồi khởi động lại ứng dụng solstone

linux.health.syncpairthisdevicewithyourjournal = đồng bộ: ghép nối thiết bị này với nhật ký của bạn

linux.health.syncpairthisdevicewithyourjournalagain = đồng bộ: ghép nối lại thiết bị này với nhật ký của bạn

linux.health.syncprogress = đồng bộ: { $progress }

linux.health.syncsyncingyourjournalisreceivingnotconfirmed = đồng bộ: đang đồng bộ; nhật ký của bạn chưa xác nhận

linux.health.syncupdaterequiredupdatethesolstoneapp = đồng bộ: cần cập nhật; cập nhật ứng dụng solstone

linux.health.syncupdatethesolstoneapp = đồng bộ: cập nhật ứng dụng solstone

linux.health.syncuptodate = đồng bộ: đã đồng bộ đầy đủ

linux.health.syncwaiting = đồng bộ: đã kết nối; đang chờ đồng bộ

linux.health.syncwaitwhilethisdeviceconfirmswithyourjourn = đồng bộ: chờ trong lúc thiết bị này xác nhận với nhật ký của bạn

linux.health.syncwaitwhilethisdeviceconnectstoyourjournal = đồng bộ: chờ trong lúc thiết bị này kết nối tới nhật ký của bạn

linux.health.thesolstoneappisnotrunningorhasnostatusyet = ứng dụng solstone chưa chạy hoặc chưa có trạng thái

linux.health.unknownjournalseenatx = thấy nhật ký không rõ tại { $address }

linux.health.unknownjournalseenthroughtherelay = thấy nhật ký không rõ qua máy chủ chuyển tiếp

linux.health.uptodateat = tình trạng đồng bộ: đã đồng bộ đầy đủ lúc { $timestamp }

linux.health.waitingforyoutoconfirmyourjournalsmarknothi = đang chờ bạn xác nhận dấu nhận biết của nhật ký. những gì đang chờ sẽ không đi vào nhật ký cho đến khi bạn xác nhận.{ $ws1 }khi sẵn sàng, chạy: { $literal2 }

linux.tray.aboutsolstone = giới thiệu về solstone

linux.tray.cachexmb = bộ nhớ đệm: { $value1 } MB

linux.tray.cantcheckwhichsessionisinfront = không kiểm tra được phiên nào ở phía trước

linux.tray.cantreachyourdesktop = không kết nối được tới màn hình nền

linux.tray.connectedallcaughtup = đã kết nối · đã xử lý xong tất cả

linux.tray.connectedwaitingcount = { $count ->
   *[other] đã kết nối · { $count } mục đang chờ
}

linux.tray.connectedwaitingunconfirmed = đã kết nối · đang chờ đồng bộ

linux.tray.connecting = đang kết nối…

linux.tray.idlescreeninactive = đang chờ (màn hình không hoạt động)

linux.tray.n15minutes = 15 phút

linux.tray.n1hour = 1 giờ

linux.tray.n30minutes = 30 phút

linux.tray.notpaired = chưa ghép nối

linux.tray.notrunning = chưa chạy

linux.tray.offlinewaitingcount = { $count ->
   *[other] ngoại tuyến · { $count } mục đang chờ
}

linux.tray.openjournal = mở nhật ký

linux.tray.opensettings = mở cài đặt

linux.tray.pausedxmremaining = { $count ->
   *[other] đã tạm dừng (còn { $count } phút)
}

linux.tray.quitsolstone = thoát solstone

linux.tray.resume = tiếp tục

linux.tray.resumexmremaining = { $count ->
   *[other] tiếp tục (còn { $count } phút)
}

linux.tray.screenintakecantstart = không thể bắt đầu tiếp nhận màn hình

linux.tray.screenintakecouldntstart = không bắt đầu được tiếp nhận màn hình

linux.tray.screenneedsattention = màn hình cần bạn xem

linux.tray.screensharingnotallowed = chưa được phép chia sẻ màn hình

linux.tray.tooltip = { $status }{ $break }{ $health }

linux.tray.untiliresume = cho đến khi tôi tiếp tục

linux.tray.waitingforscreenintake = đang chờ tiếp nhận màn hình

linux.tray.waitingforyourdesktop = đang chờ màn hình nền

linux.tray.waitingnoneofyoursessionsisinfront = đang chờ (không có phiên nào ở phía trước)

linux.tray.waitingyoursessionisntinfront = đang chờ (phiên của bạn không ở phía trước)
