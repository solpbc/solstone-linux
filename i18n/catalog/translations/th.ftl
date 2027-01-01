linux.about.ageday = { $count ->
       *[other] { $formatted } วันที่แล้ว
    }

linux.about.agehour = { $count ->
       *[other] { $formatted } ชั่วโมงที่แล้ว
    }

linux.about.ageminute = { $count ->
       *[other] { $formatted } นาทีที่แล้ว
    }

linux.about.app = แอปเดสก์ท็อป linux

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = journal

linux.about.lastseen = { $journal } · พบล่าสุด { $age }

linux.about.now = เมื่อสักครู่

linux.about.unknown = ไม่ทราบเวอร์ชันของ journal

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

linux.addmore.browseall = เลือกดูตัวนำเข้าทั้งหมดใน journal ของคุณ

linux.addmore.browsealldesc = บันทึกประจำวัน บล็อก แชต AI บันทึกย่อ และข้อมูลร่างกาย

linux.addmore.checkingstatusnote = กำลังตรวจสอบสถานะ…

linux.addmore.choosefiles = เลือกไฟล์บนคอมพิวเตอร์นี้

linux.addmore.choosefilesdesc = PDF เสียง รูปภาพ หรือข้อมูลส่งออกจากแอป

linux.addmore.devicesunavailable = โหลดไม่ได้ว่าอุปกรณ์อื่นของคุณเครื่องใดใช้แหล่งข้อมูลเหล่านี้อยู่ในตอนนี้

linux.addmore.empty = ไม่พบรายการที่ตรงกับ "{ $query }"

linux.addmore.guide = คู่มือ

linux.addmore.includesfamily = รวมถึง { $member }

linux.addmore.loadingnote = กำลังตรวจสอบ journal ของคุณ…

linux.addmore.localbrowsersdesc = หน้าเว็บในเว็บไซต์ที่คุณอนุญาตในเบราว์เซอร์

linux.addmore.localfoldersdesc = โน้ต เอกสาร และรูปภาพจากโฟลเดอร์ที่เลือก

linux.addmore.localobsidiandesc = โน้ต Markdown จาก vault บนเครื่องนี้

linux.addmore.localscreendesc = หน้าจอและกิจกรรมบนเดสก์ท็อปของคุณ

linux.addmore.localscreenshotsdesc = ภาพหน้าจอที่บันทึกไว้บนคอมพิวเตอร์นี้

linux.addmore.localterminaldesc = เซสชัน tmux บนคอมพิวเตอร์นี้

linux.addmore.offlinenote = เชื่อมต่อกับ journal ของคุณไม่ได้ในตอนนี้ แหล่งข้อมูลบนคอมพิวเตอร์นี้และการนำเข้าไฟล์ยังทำงานได้

linux.addmore.openfailed = เปิด journal ของคุณไม่ได้ในตอนนี้ ลองอีกครั้ง

linux.addmore.openimports = เปิดรายการนำเข้าใน journal ของคุณ

linux.addmore.opensources = เปิดแหล่งข้อมูลใน journal ของคุณ

linux.addmore.refusednote = journal ของคุณหยุดรับคอมพิวเตอร์เครื่องนี้แล้ว จับคู่อีกครั้งเพื่อดูแหล่งข้อมูลที่เชื่อมต่อกับ journal ตัวนำเข้าแอป และแหล่งข้อมูลสำหรับอุปกรณ์อื่นของคุณ

linux.addmore.searcharia = ค้นหาแหล่งข้อมูล แอป และรายการนำเข้า

linux.addmore.searchplaceholder = ค้นหาแหล่งข้อมูล แอป หรือข้อมูลส่งออก

linux.addmore.sectionimports = นำเข้าไฟล์หรือจากแอปอื่น

linux.addmore.sectionlocal = บนคอมพิวเตอร์นี้

linux.addmore.sectionlocalactive = ใช้งานอยู่แล้ว

linux.addmore.sectionotherdevices = ใช้ได้บนอุปกรณ์อื่นของคุณ

linux.addmore.sectionsyncs = เชื่อมต่อกับ journal ของคุณ

linux.addmore.servicedownnote = แอป solstone ไม่ได้ทำงานอยู่หรือไม่ตอบสนองในตอนนี้

linux.addmore.setup = ตั้งค่า

linux.addmore.unpairednote = เชื่อมต่อ journal เพื่อดูแหล่งข้อมูลที่เชื่อมต่อกับ journal ตัวนำเข้าแอป และแหล่งข้อมูลสำหรับอุปกรณ์อื่นของคุณ

linux.addmore.unsupportednote = อัปเดต journal ของคุณเพื่อเลือกดูแหล่งข้อมูลของ journal และตัวนำเข้าที่นี่

linux.addmore.usedon = ใช้งานบน { $devices }

linux.bin.solstoneterminal.couldnotinstallsiginthandler = ติดตั้งตัวจัดการ { $literal1 } ไม่ได้: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = ติดตั้งตัวจัดการ { $literal1 } ไม่ได้: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: ต้องระบุพาธแบบสัมบูรณ์ของไฟล์ที่เรียกใช้

linux.bin.solstoneterminal.nothinghere = { $value1 }: ไม่มีรายการที่นี่

linux.bin.solstoneterminal.stillrunning = { $value1 }: ยังทำงานอยู่

linux.browser.status.browserconnected = เบราว์เซอร์: { $value1 } เชื่อมต่อแล้ว

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }หน้าเว็บจากเบราว์เซอร์ขนาด { $value1 } อยู่บนคอมพิวเตอร์นี้ รอเข้า journal ของคุณ

linux.browser.status.chromeedge = Chrome หรือ Edge

linux.browser.status.ifyouhaventyet = { $ws1 }หากยังไม่ได้ติดตั้ง ให้เพิ่มส่วนขยาย solstone ใน { $served }: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.cli.agreewithoutbeingasked = ยืนยันโดยไม่ต้องถาม

linux.cli.anothercopyofthesolstoneappisalreadyrunning = แอป solstone อีกชุดกำลังทำงานอยู่ในเซสชันที่ลงชื่อเข้าใช้นี้ แอปชุดนี้จึงไม่ได้เริ่ม หยุดอีกชุดหนึ่งแล้วลองอีกครั้ง

linux.cli.browserendpointisnottrusted = ปลายทางเบราว์เซอร์ไม่น่าเชื่อถือ

linux.cli.cachex = แคช:{ $ws1 }{ $value1 }

linux.cli.cachexnotcreatedyet = แคช:{ $ws1 }{ $value1 } (ยังไม่ได้สร้าง)

linux.cli.commandoutputexceededitsbound = ผลลัพธ์ของคำสั่งเกินขีดจำกัด

linux.cli.commandtimedout = คำสั่งหมดเวลา

linux.cli.configupdateerrorx = อัปเดตการกำหนดค่าไม่ได้: { $error }

linux.cli.configx = การกำหนดค่า: { $value1 }

linux.cli.confirmyourjournalsmarkexitcodes0pairedand = ยืนยันเครื่องหมายของ journal ของคุณ{ $ws1 }รหัสจบการทำงาน:{ $ws2 }0{ $ws3 }จับคู่และยืนยันแล้ว หรือเคยยืนยันแล้ว{ $ws4 }1{ $ws5 }ไม่ได้จับคู่ ไม่มีการเปลี่ยนแปลง หรือไม่มีเทอร์มินัล{ $ws6 }2{ $ws7 }ใช้คำสั่งไม่ถูกต้อง{ $ws8 }5{ $ws9 }พักไว้

linux.cli.couldnotdiscardthebrowserpagesx = ทิ้งหน้าเว็บจากเบราว์เซอร์ไม่ได้: { $error }

linux.cli.couldnotstartx = เริ่มไม่ได้: { $error }

linux.cli.couldntkeepthatlinkforthe = เก็บลิงก์นั้นไว้สำหรับหน้าต่างไม่ได้: { $error }

linux.cli.credentialabsent = ไม่มีข้อมูลยืนยันตัวตน

linux.cli.discardfailed = ทิ้งข้อมูลไม่สำเร็จ

linux.cli.discardreplytoolarge = คำตอบการทิ้งข้อมูลใหญ่เกินไป

linux.cli.discardwaitingbrowserpages = ละทิ้งหน้าเว็บที่รอส่ง

linux.cli.drawcursor = แสดงเคอร์เซอร์

linux.cli.editsettings = แก้ไขการตั้งค่า

linux.cli.enterapositiveinteger = ป้อนจำนวนเต็มบวก

linux.cli.enteryorn = ป้อน { $literal1 } หรือ { $literal2 }

linux.cli.erroreditingsettingsx = แก้ไขการตั้งค่าไม่ได้: { $error }

linux.cli.errorx = ข้อผิดพลาด: { $error }

linux.cli.howmanyminutestopausefordefaultuntilyouresu = ระยะเวลาที่พักเป็นนาที (ค่าเริ่มต้น: จนกว่าคุณจะให้ทำต่อ)

linux.cli.installgnomeandkwinactivityhelperassets = ติดตั้งไฟล์ของตัวช่วยกิจกรรมสำหรับ { $command1 } และ { $command2 }

linux.cli.installsystemduserservice = ติดตั้งบริการ systemd สำหรับผู้ใช้

linux.cli.invaliddiscardreply = คำตอบการทิ้งข้อมูลไม่ถูกต้อง

linux.cli.journalversionx = เวอร์ชันของ journal: { $version-str }

linux.cli.linkedprivatestateisalreadyinuse = กำลังใช้สถานะส่วนตัวที่เชื่อมไว้อยู่แล้ว

linux.cli.missingexecutabledirectory = ไม่พบไดเรกทอรีของไฟล์ที่เรียกใช้

linux.cli.moveexistingsolstonetmuxinto = ย้าย solstone สำหรับ { $command0 } ที่มีอยู่เข้ามาในแอปนี้

linux.cli.nosessionbussothereisnodesktoptosetupx = ไม่มีบัสเซสชัน จึงตั้งค่าเดสก์ท็อปไม่ได้: { $error }

linux.cli.notset = (ยังไม่ได้ตั้ง)

linux.cli.pairthisdevicewithyourjournal = จับคู่อุปกรณ์นี้กับ journal ของคุณ

linux.cli.pairthisdevicewithyourjournalexitcodes0pair = จับคู่อุปกรณ์นี้กับ journal ของคุณ{ $ws1 }รหัสจบการทำงาน:{ $ws2 }0{ $ws3 }จับคู่และยืนยันแล้ว หรือเคยยืนยันแล้ว{ $ws4 }1{ $ws5 }ไม่ได้จับคู่ ไม่มีการเปลี่ยนแปลง หรือไม่มีเทอร์มินัล{ $ws6 }2{ $ws7 }ใช้คำสั่งไม่ถูกต้อง{ $ws8 }5{ $ws9 }พักไว้

linux.cli.pauseintake = พักการรับข้อมูล

linux.cli.resumeintake = รับข้อมูลต่อ

linux.cli.screenaudiodesktopactivityoff = หน้าจอ เสียง และกิจกรรมบนเดสก์ท็อป: on หรือ off

linux.cli.segmentdurationinsecondsdefault300 = ระยะเวลาต่อช่วงเป็นวินาที (ค่าเริ่มต้น: 300)

linux.cli.segmentintervalseconds = ระยะเวลาต่อช่วง (วินาที)

linux.cli.servicex = { $ws1 }บริการ: { $value1 }

linux.cli.settingsboolprompt = { $label } [{ $answer }]:{ $ws1 }

linux.cli.settingsintprompt = { $label } [{ $current }]:{ $ws1 }

linux.cli.settingssavedtox = { $ws1 }บันทึกการตั้งค่าที่ { $value1 } แล้ว

linux.cli.setupappalreadyrunning = เริ่มตั้งค่าไม่ได้เพราะแอป solstone กำลังทำงาน หยุดแอป solstone ก่อนแล้วลองอีกครั้ง ไม่มีการอ่านข้อมูลที่ป้อน สถานะแอป การกำหนดค่า และสถานะส่วนตัวยังคงเดิม

linux.cli.setupconfigfailed = ตั้งค่าไม่สำเร็จก่อนจับคู่ เพราะแอป solstone อัปเดตการกำหนดค่าอย่างปลอดภัยไม่ได้

linux.cli.setupconnectionfailed = ตั้งค่าไม่สำเร็จ แอป solstone เชื่อมต่อกับ journal ของคุณไม่ได้

linux.cli.setupfailedx = ตั้งค่าไม่สำเร็จ: { $error }

linux.cli.setupthegnomepaneliconwherepauseandresumel = ตั้งค่าไอคอนบนแผงของ { $command1 } เพื่อใช้พักและทำต่อ

linux.cli.showstatus = แสดงสถานะ

linux.cli.showwhetherterminaliswhat = แสดงว่าการรับข้อมูลจากเทอร์มินัลเปิดอยู่หรือไม่และกำลังทำอะไร

linux.cli.showyourappandjournalversions = แสดงเวอร์ชันแอปและ journal ของคุณ

linux.cli.startpaused = เริ่มในสถานะพัก

linux.cli.startupcouldnotcontinuebecausethesolstoneapp = เริ่มทำงานต่อไม่ได้เพราะแอป solstone ล้างสถานะการซิงก์จากการทำงานครั้งก่อนไม่ได้ ตรวจว่าแอป solstone เขียนข้อมูลบนเครื่องได้ แล้วลองอีกครั้ง

linux.cli.startupcouldnotcontinuebecausethesolstoneapp2 = เริ่มทำงานต่อไม่ได้เพราะแอป solstone เตรียมข้อมูลบนเครื่องอย่างปลอดภัยไม่ได้ ตรวจว่าแอป solstone เขียนข้อมูลบนเครื่องได้ แล้วลองอีกครั้ง

linux.cli.streamnamedefaultstohostnamederived = ชื่อสตรีมข้อมูล (ค่าเริ่มต้นมาจากชื่อโฮสต์)

linux.cli.streamx = สตรีมข้อมูล: { $stream }

linux.cli.terminaloffstatus = เทอร์มินัล: { $command3 } หรือ status

linux.cli.thesetakeeffectthenexttimethesolstoneappsta = การตั้งค่าเหล่านี้จะมีผลเมื่อแอป solstone เริ่มทำงานครั้งถัดไป

linux.cli.thesolstoneappforlinuxtakesinwhatyousharew = แอป solstone สำหรับ linux รับสิ่งที่คุณแชร์กับแอป และทั้งหมดจะไปยัง journal ของคุณ เป็นส่วนหนึ่งของ solstone

linux.cli.turnterminal = เปิดการรับข้อมูลจากเทอร์มินัล

linux.cli.turnterminaloff = ปิดการรับข้อมูลจากเทอร์มินัล

linux.cli.uninstallsystemduserservice = ถอนการติดตั้งบริการ systemd สำหรับผู้ใช้

linux.cli.verifyinstallprerequisites = ตรวจข้อกำหนดก่อนติดตั้ง

linux.cli.windowscopeexitedx = สโคปของหน้าต่างสิ้นสุดแล้ว: { $status }

linux.clipboard.agentinstructions = แอป solstone สำหรับ linux (ที่เก็บโค้ด: { $repo })
    ซอร์ส: { $repository }
    อ่าน INSTALL.md ที่ { $install } สำหรับการตั้งค่าและสถาปัตยกรรม
    การกำหนดค่า: { $config_path }
    ช่วงข้อมูล: { $captures_dir }
    บันทึกระบบ: { $logs }
    บริการ: { $service }

linux.control.screenandaudioneedyourdesktopsession = หน้าจอและเสียง: ต้องใช้เดสก์ท็อปเซสชันของคุณ แต่ไม่มีเซสชันที่กำลังทำงาน

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }solstone สำหรับ { $literal2 } ถูกหยุดไว้ การรับข้อมูลจากเทอร์มินัลจึงยังปิดอยู่

linux.control.terminalhistorycontinued = { $ws1 }ประวัติเทอร์มินัล: รับต่อแล้ว

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }ประวัติเทอร์มินัล: รับต่อแล้วภายใต้การจับคู่เดิม

linux.control.thesolstoneappdidnotanswerin = แอป solstone ตอบไม่ทันเวลา รอสักครู่แล้วลองอีกครั้ง

linux.control.thesolstoneappisntrunning = { $ws1 }แอป solstone ไม่ได้ทำงานอยู่

linux.control.thesolstoneappisntrunningstart = แอป solstone ไม่ได้ทำงานอยู่ เปิดแอปแล้วลองอีกครั้ง

linux.control.thesolstoneappisstartingtryagain = แอป solstone กำลังเริ่มทำงาน รอสักครู่แล้วลองอีกครั้ง

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }ต้องตรวจสอบ: ติดต่อฝ่ายช่วยเหลือ

linux.copy.aboutheading = เกี่ยวกับ solstone

linux.copy.aboutmadeby = จัดทำโดย { $literal1 }

linux.copy.activityonly = เฉพาะกิจกรรม

linux.copy.activityroute = เส้นทางข้อมูลกิจกรรม

linux.copy.anythingwaitingsyncstaysthis = สิ่งที่รอซิงก์จะอยู่บนคอมพิวเตอร์นี้ เรียกใช้ { $literal1 } เพื่อดูว่าต้องทำอะไร

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = สิ่งที่รอซิงก์จะอยู่บนคอมพิวเตอร์นี้ แอป solstone จะลองอีกครั้งเมื่อติดต่อ journal ของคุณได้

linux.copy.appsleftoutofdesktopactivity = แอปที่เว้นไว้จากกิจกรรมบนเดสก์ท็อป

linux.copy.appversion = เวอร์ชันแอป

linux.copy.attentioncount = { $count ->
       *[other] ต้องตรวจสอบ { $formatted } รายการ
    }

linux.copy.audio = เสียง

linux.copy.audiointakecancontinue = รับเสียงต่อได้

linux.copy.availablelogsareshownbelowcheckthenotesforg = บันทึกระบบที่มีแสดงอยู่ด้านล่าง ตรวจดูหมายเหตุว่ามีช่วงที่ขาดหายหรือไม่ก่อนบันทึกสำเนา

linux.copy.cancelpairing = ยกเลิกการจับคู่

linux.copy.checkingstatus = กำลังตรวจสอบสถานะ…

linux.copy.checkstatus = ตรวจสอบสถานะ

linux.copy.choose = เลือก

linux.copy.choosefolder = เลือกโฟลเดอร์

linux.copy.choosefolder.v4cba918b = เลือกโฟลเดอร์…

linux.copy.chooseobsidianvault = เลือก vault ของ { $literal1 } ของคุณ

linux.copy.configfile = ไฟล์การกำหนดค่า

linux.copy.confirming = กำลังยืนยัน…

linux.copy.confirmyourjournalsmark = ยืนยันเครื่องหมายของ journal ของคุณ

linux.copy.connected = เชื่อมต่อกับ

linux.copy.connecting = กำลังเชื่อมต่อ…

linux.copy.connectjournal = เชื่อมต่อกับ journal ของคุณ

linux.copy.copysaved = บันทึกสำเนาแล้ว

linux.copy.couldntcheckwhetherallyoursettingsweresaved = ตรวจไม่ได้ว่าบันทึกการตั้งค่าทั้งหมดแล้วหรือไม่ อ่านการตั้งค่าอีกครั้งก่อนลองใหม่

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = ตรวจไม่ได้ว่าพักการรับข้อมูลแล้วหรือไม่ ตรวจสอบสถานะก่อนลองอีกครั้ง

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = ตรวจไม่ได้ว่ากลับมารับข้อมูลแล้วหรือไม่ ตรวจสอบสถานะก่อนลองอีกครั้ง

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = ตรวจไม่ได้ว่าจับคู่สำเร็จหรือไม่ ตรวจสอบสถานะก่อนลองอีกครั้ง

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = เปิดลิงก์นั้นไม่ได้ ไปที่ { $literal1 } หรือส่งอีเมลไปที่ { $literal2 }

linux.copy.couldntopenthesolstonewindow = เปิดหน้าต่าง solstone ไม่ได้

linux.copy.couldntopenthesolstonewindowopenxfordetails = เปิดหน้าต่าง solstone ไม่ได้ เปิด { $path } เพื่อดูรายละเอียด

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = เปิดเบราว์เซอร์ไม่ได้ ลองอีกครั้งหรือเปิด journal ของคุณจากที่อยู่เดิม

linux.copy.couldntpauseintaketryagain = พักการรับข้อมูลไม่ได้ ลองอีกครั้ง

linux.copy.couldntreadthelogfilestryagain = อ่านไฟล์บันทึกระบบไม่ได้ ลองอีกครั้ง

linux.copy.couldntreadthelogstryagain = อ่านบันทึกระบบไม่ได้ ลองอีกครั้ง

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = อ่านสถานะของแอป solstone ไม่ได้ ตรวจว่าแอปกำลังทำงานหรือไม่ แล้วลองอีกครั้ง

linux.copy.couldntreadyoursettingstryagainbeforemaking = อ่านการตั้งค่าของคุณไม่ได้ ลองอีกครั้งก่อนเปลี่ยนการตั้งค่า

linux.copy.couldntrestartthesolstoneappcheckthedetails = เริ่มแอป solstone ใหม่ไม่ได้ ตรวจรายละเอียดแล้วลองอีกครั้ง

linux.copy.couldntresumeintaketryagain = รับข้อมูลต่อไม่ได้ ลองอีกครั้ง

linux.copy.couldntsaveactivityintaketryagain = บันทึกการตั้งค่าการรับข้อมูลกิจกรรมไม่ได้ ลองอีกครั้ง

linux.copy.couldntsaveallyoursettingsyoureditsarestill = บันทึกการตั้งค่าทั้งหมดไม่ได้ การแก้ไขของคุณยังอยู่ที่นี่ ลองอีกครั้ง

linux.copy.couldntsavethecopytrysavingtoanotherfolder = บันทึกสำเนาไม่ได้ ลองบันทึกในโฟลเดอร์อื่น

linux.copy.couldntsaveyouranswertryagain = บันทึกคำตอบของคุณไม่ได้ ลองอีกครั้ง

linux.copy.couldntsaveyoursettingscheckthedetailsthent = บันทึกการตั้งค่าของคุณไม่ได้ ตรวจรายละเอียดแล้วลองอีกครั้ง

linux.copy.couldntstartthesolstoneappcheckthedetailsth = เริ่มแอป solstone ไม่ได้ ตรวจรายละเอียดแล้วลองอีกครั้ง

linux.copy.couldntverify = ยืนยันไม่ได้

linux.copy.couldntverifyjournalso = ยืนยัน journal ของคุณไม่ได้ จึงไม่ได้เชื่อมต่อ ลองอีกครั้งหรือวางลิงก์จับคู่

linux.copy.couldntworkoutthismarksotheresnothingtoco = ระบุเครื่องหมายนี้ไม่ได้ จึงไม่มีเครื่องหมายให้เทียบ ระบบยังใช้การจับคู่ปัจจุบัน

linux.copy.couldntworkoutyourjournalsmarksotheresnot = ระบุเครื่องหมายของ journal นั้นไม่ได้ จึงไม่มีเครื่องหมายให้เทียบ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณ แล้วลองอีกครั้ง

linux.copy.countwaitingsync = รอซิงก์ { $count } รายการ

linux.copy.d1 = เมื่อเปิดใช้ แอป solstone จะรับภาพหน้าจอที่คุณถ่ายบนคอมพิวเตอร์นี้ และ journal ของคุณจะเก็บแต่ละภาพตามนาทีที่คุณถ่าย

linux.copy.d10 = เครื่องมือถ่ายภาพหน้าจอบางโปรแกรมบันทึกเมื่อคุณสั่งเท่านั้น ภาพหน้าจอที่ไม่ได้บันทึกจะไม่เข้ามา

linux.copy.d15 = ข้อมูลเพิ่มเติม

linux.copy.d8 = ไม่พบโฟลเดอร์ Screenshots บนคอมพิวเตอร์นี้ เลือกโฟลเดอร์ที่ใช้เก็บภาพหน้าจอ

linux.copy.d8pickertitle = เลือกโฟลเดอร์ที่ใช้บันทึกภาพหน้าจอ

linux.copy.desktopactivity = กิจกรรมบนเดสก์ท็อป

linux.copy.desktopactivityisonwheneverthesolstoneapptak = กิจกรรมบนเดสก์ท็อปเปิดอยู่เมื่อแอป solstone รับข้อมูลหน้าจอของคุณ และเมื่อพักจะพักทั้งสองอย่าง แอป solstone รับข้อมูลแอป ชื่อหน้าต่าง ที่อยู่เว็บ และเวลาที่ใช้งานหรือไม่ได้ใช้งานตามที่คุณแชร์กับแอป solstone และทั้งหมดจะไปยัง journal ของคุณ

linux.copy.doesthismatchyourjournal = ตรงกับ journal ของคุณไหม?

linux.copy.drawcursor = แสดงเคอร์เซอร์

linux.copy.enterawholenumbergreaterthan0 = ป้อนจำนวนเต็มที่มากกว่า 0

linux.copy.foundjournalthiscomputer = พบ journal ของคุณบนคอมพิวเตอร์นี้

linux.copy.from = จาก { $folder }

linux.copy.getafreshlink = รับลิงก์ใหม่

linux.copy.gethelp = ขอความช่วยเหลือ

linux.copy.healthdetails = รายละเอียดสถานะระบบ

linux.copy.heldinvitechecking = กำลังตรวจสอบ…

linux.copy.heldinvitediscard = ละทิ้งคำเชิญ

linux.copy.heldinviteneedsupdatebody = คำเชิญนี้ต้องใช้ journal เวอร์ชันใหม่กว่าที่รองรับการแชร์ คำเชิญจะยังบันทึกอยู่บนอุปกรณ์นี้ จึงไม่ต้องให้ส่งใหม่ เมื่ออัปเดต journal ของคุณแล้ว ลองอีกครั้ง

linux.copy.heldinviteneedsupdatetitle = journal ของคุณยังเปิดคำเชิญนี้ไม่ได้

linux.copy.heldinvitenotreadybody = journal ของคุณยังอยู่ระหว่างการตั้งค่าหรือกู้คืน คำเชิญจะยังบันทึกอยู่บนอุปกรณ์นี้ จึงไม่ต้องให้ส่งใหม่ ดำเนินการให้เสร็จใน journal แล้วลองอีกครั้ง

linux.copy.heldinvitenotreadytitle = journal ของคุณยังไม่พร้อม

linux.copy.heldinvitestillneedsupdate = ตรวจสอบเมื่อสักครู่ journal ของคุณยังเปิดคำเชิญนี้ไม่ได้

linux.copy.heldinvitestillnotready = ตรวจสอบเมื่อสักครู่ journal ของคุณยังอยู่ระหว่างการตั้งค่าหรือกู้คืน

linux.copy.heldinviteunreachable = ตรวจสอบ journal ของคุณไม่ได้ในตอนนี้ คำเชิญยังบันทึกอยู่บนอุปกรณ์นี้ ลองอีกครั้งในอีกสักครู่

linux.copy.help = ความช่วยเหลือ

linux.copy.helpreport = รายงานปัญหา

linux.copy.intake = การรับข้อมูล

linux.copy.intakeisntrunning = การรับข้อมูลไม่ได้ทำงานอยู่

linux.copy.intakeispauseduntilyouresume = การรับข้อมูลพักอยู่จนกว่าคุณจะให้ทำต่อ

linux.copy.intakeisrunning = กำลังรับข้อมูล

linux.copy.journal = journal

linux.copy.journal3 = journal ของคุณ

linux.copy.journaldetails = รายละเอียด journal

linux.copy.journallinkinvalidbody = คัดลอกลิงก์แบบเต็มจากแชตแล้วเปิดอีกครั้ง

linux.copy.journallinkinvalidtitle = ลิงก์ journal นี้ไม่ถูกต้อง

linux.copy.journalneedsupdatebeforeit = ต้องอัปเดต journal ของคุณก่อนจึงจะรับโน้ตเหล่านี้ได้ โน้ตจะรออยู่บนคอมพิวเตอร์นี้

linux.copy.journalsetupaction = ตั้งค่า journal บนคอมพิวเตอร์นี้

linux.copy.journalsetupfailed = เตรียม journal ของคุณไม่ได้ เรียกใช้ { $literal1 } ในเทอร์มินัลเพื่อดูสิ่งที่ต้องตรวจสอบ

linux.copy.journalsetupinbrowser = ตั้งค่าให้เสร็จในเบราว์เซอร์

linux.copy.journalsetupinstall = ติดตั้ง journal

linux.copy.journalsetupnotinstalled = ยังไม่ได้ติดตั้ง journal บนคอมพิวเตอร์นี้

linux.copy.journalsetupopenfailed = เตรียม journal ของคุณแล้ว แต่เบราว์เซอร์ไม่เปิด เรียกใช้ { $literal1 } ในเทอร์มินัลเพื่อตั้งค่าให้เสร็จ

linux.copy.journalsetuppreparing = กำลังเตรียม journal ของคุณ…

linux.copy.keepdesktopactivityonwhilepaused = ให้กิจกรรมบนเดสก์ท็อปทำงานต่อขณะพัก

linux.copy.lastchecked = ตรวจสอบล่าสุด

linux.copy.lastdelivery = ส่งล่าสุด

linux.copy.lastdeliveryvalue = ส่งล่าสุด: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = linux ไม่จำแนกหน้าต่างส่วนตัว

linux.copy.mark = เครื่องหมาย

linux.copy.markunavailable = ดูเครื่องหมายไม่ได้

linux.copy.moveit = ย้าย

linux.copy.movesolstonetmux = ย้าย solstone สำหรับ { $literal1 } เข้ามาไหม?

linux.copy.needahandreachahumanwerehappytohelp = ต้องการความช่วยเหลือไหม? ติดต่อเราได้ เรายินดีช่วย

linux.copy.needattention = ต้องตรวจสอบ

linux.copy.needsattention = ต้องตรวจสอบ

linux.copy.newpairingcancelled = ยกเลิกการจับคู่ใหม่แล้ว

linux.copy.newpairingcancelledyourcurrentpairingstaysin = ยกเลิกการจับคู่ใหม่แล้ว ระบบยังใช้การจับคู่ปัจจุบัน

linux.copy.nologfilesareavailableyettryagainafterusing = ยังไม่มีไฟล์บันทึกระบบ ลองอีกครั้งหลังใช้แอป

linux.copy.norecentlogsareavailableyettryagainafterusi = ยังไม่มีบันทึกระบบล่าสุด ลองอีกครั้งหลังใช้แอป

linux.copy.notpresented = ไม่ได้ · แสดง

linux.copy.nothingthiscomputerhaskept = ไม่มีข้อมูลที่คอมพิวเตอร์นี้เก็บไว้ถูกส่งไปยัง journal นั้นผ่านลิงก์นี้ คุณอาจวางลิงก์ผิดหรือมีบางอย่างผิดปกติ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วลองอีกครั้ง หรือส่งอีเมลถึงเราที่ { $literal1 } เพื่อขอความช่วยเหลือ

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = ข้อมูลที่รออยู่จะยังไม่เข้า journal ของคุณจนกว่าคุณจะยืนยัน

linux.copy.notpaired = ยังไม่ได้จับคู่

linux.copy.notreachingyourjournalrightnow = ตอนนี้ยังส่งไม่ถึง journal ของคุณ

linux.copy.notthisdevice = ไม่อยู่บนอุปกรณ์นี้

linux.copy.notyet = ยังไม่มี

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = journal ของคุณมี vault ชื่อ { $vault } จากอุปกรณ์อีกเครื่องอยู่แล้ว หากดำเนินการต่อ การเปลี่ยนแปลงจากทั้งสองอุปกรณ์จะไปยัง journal ของคุณ

linux.copy.obsidianwarningdate = journal ของคุณมี vault ชื่อ { $vault } จากอุปกรณ์อีกเครื่องอยู่แล้ว อัปเดตล่าสุด { $date } หากดำเนินการต่อ การเปลี่ยนแปลงจากทั้งสองอุปกรณ์จะไปยัง journal ของคุณ

linux.copy.obsidianwarningdevice = journal ของคุณมี vault ชื่อ { $vault } จาก { $device } อยู่แล้ว หากดำเนินการต่อ การเปลี่ยนแปลงจากทั้งสองอุปกรณ์จะไปยัง journal ของคุณ

linux.copy.obsidianwarningdevicedate = journal ของคุณมี vault ชื่อ { $vault } จาก { $device } อยู่แล้ว อัปเดตล่าสุด { $date } หากดำเนินการต่อ การเปลี่ยนแปลงจากทั้งสองอุปกรณ์จะไปยัง journal ของคุณ

linux.copy.off = ปิด

linux.copy.offmeansnonethreegoes = เมื่อปิด ทั้ง 3 อย่างจะไม่เข้า journal ของคุณ ไม่ว่าเดสก์ท็อปจะทำอะไรอยู่

linux.copy.ofinyourjournal = { $done } จาก { $total } รายการอยู่ใน journal ของคุณ

linux.copy.omittedbytes = { $count ->
       *[other] { $break }[ละไว้ { $formatted } ไบต์]{ $break }
    }

linux.copy.on = เปิด

linux.copy.openthenetworkappinyourjournalandgetapairi = เปิดหน้าเครือข่ายใน journal ของคุณและรับลิงก์จับคู่

linux.copy.openyourjournal = เปิด journal ของคุณ

linux.copy.otherfilesinstaywheretheyare = ไฟล์อื่นใน { $folder } จะอยู่ที่เดิม

linux.copy.pairadevice = จับคู่อุปกรณ์

linux.copy.pairagain = จับคู่อีกครั้ง

linux.copy.pairing = กำลังจับคู่…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = ยกเลิกการจับคู่แล้ว รับลิงก์จับคู่ใหม่จาก journal ของคุณเมื่อพร้อม

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = จับคู่ไม่สำเร็จ รับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วลองอีกครั้ง

linux.copy.pairinglink = ลิงก์จับคู่

linux.copy.partthisvaultcant = อ่าน vault นี้บางส่วนไม่ได้ ตรวจสอบสิทธิ์ของโฟลเดอร์ภายใน ส่วนที่เหลือจะยังส่งไปยัง journal ของคุณ

linux.copy.pasteapairinglinkfromyourjournal = วางลิงก์จับคู่จาก journal ของคุณ

linux.copy.pastepairinglink = วางลิงก์จับคู่

linux.copy.pause = พัก

linux.copy.paused = พักอยู่

linux.copy.pausing = กำลังพัก…

linux.copy.quit = ออกจาก solstone

linux.copy.quitfailed = หยุดแอป solstone ไม่ได้ ลองอีกครั้ง

linux.copy.readinglogs = กำลังอ่านบันทึกระบบ…

linux.copy.readrecentlogs = อ่านบันทึกระบบล่าสุด

linux.copy.readsettingsagain = อ่านการตั้งค่าอีกครั้ง

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = อ่านบันทึกระบบด้านล่าง แล้วเลือกว่าจะบันทึกสำเนาหรือไม่

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = อ่านบันทึกระบบล่าสุดของแอป solstone ก่อนบันทึกสำเนาเพื่อรายงานปัญหา จะไม่มีการส่งข้อมูลจากหน้านี้

linux.copy.recentlogs = บันทึกระบบล่าสุด

linux.copy.restarting = กำลังเริ่มใหม่…

linux.copy.restartneeded = ต้องเริ่มใหม่

linux.copy.restartthesolstoneapp = เริ่มแอป solstone ใหม่

linux.copy.resume = ทำต่อ

linux.copy.resuming = กำลังทำต่อ…

linux.copy.s1 = ภาพหน้าจอ

linux.copy.s10counting = กำลังตรวจสอบ…

linux.copy.s10today = เริ่มตั้งแต่วันนี้

linux.copy.s11 = เลือกว่าจะเริ่มย้อนหลังไปเท่าไร แล้วนำเข้า

linux.copy.s12 = นับภาพหน้าจอของคุณไม่ได้

linux.copy.s14 = ภาพหน้าจอที่อยู่ใน journal ของคุณแล้วจะยังอยู่แม้คุณจะลบจากโฟลเดอร์

linux.copy.s15 = สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่เมื่อคุณพักหรือปิดตัวเลือกนี้

linux.copy.s16computer = ภาพหน้าจอที่คุณถ่ายขณะพักจะไม่ถูกนำเข้า

linux.copy.s17 = ภาพหน้าจอที่อยู่ใน journal ของคุณแล้วจะไม่ถูกนำเข้าซ้ำ

linux.copy.s19 = รอส่งเข้า journal ของคุณ

linux.copy.s21 = กำลังรอการอัปเดต journal ภาพหน้าจอของคุณยังรออยู่บนคอมพิวเตอร์นี้

linux.copy.s22 = โฟลเดอร์

linux.copy.s23 = แอป solstone จะรับเฉพาะไฟล์ที่ระบุได้ว่าเป็นภาพหน้าจอ

linux.copy.s7 = ก่อนวันนี้

linux.copy.s9 = คุณจะเห็นจำนวนภาพหน้าจอก่อนนำเข้า

linux.copy.saveacopy = บันทึกสำเนา…

linux.copy.savesettings = บันทึกการตั้งค่า

linux.copy.saving = กำลังบันทึก…

linux.copy.savingcopy = กำลังบันทึกสำเนา…

linux.copy.savingwritesexactlythepreviewabove = ระบบจะบันทึกตรงตามตัวอย่างด้านบน

linux.copy.screen = หน้าจอ

linux.copy.screenandaudioarepauseduntilyouresumedesktop = การรับหน้าจอและเสียงพักอยู่จนกว่าคุณจะให้ทำต่อ กิจกรรมบนเดสก์ท็อปยังดำเนินต่อ

linux.copy.screenandaudiostillpausedesktopactivitykeeps = หากเปิดตัวเลือกนี้ การพักจะหยุดหน้าจอและเสียง แต่กิจกรรมบนเดสก์ท็อปยังเปิดอยู่

linux.copy.screenaudiodesktopactivity = หน้าจอ เสียง และกิจกรรมบนเดสก์ท็อป

linux.copy.screenintakeiswaiting = กำลังรอรับข้อมูลหน้าจอ

linux.copy.screenshotslookback76 = 30 วันที่ผ่านมา

linux.copy.screenshotslookback77 = 6 เดือนที่ผ่านมา

linux.copy.screenshotslookback78 = ปีที่ผ่านมา

linux.copy.screenshotslookback79 = ทั้งหมด

linux.copy.screenshotslookback80 = ไม่รวมข้อมูลก่อนวันนี้

linux.copy.seconds = วินาที

linux.copy.segmentinterval = ระยะเวลาต่อช่วง

linux.copy.settings = การตั้งค่า

linux.copy.settingsactivityonlyhelp = เฉพาะกิจกรรมบนเดสก์ท็อป ปิดการรับหน้าจอและเสียง

linux.copy.settingssaved = บันทึกการตั้งค่าแล้ว

linux.copy.solstoneappcantread = แอป solstone อ่าน vault นี้ไม่ได้ ตรวจสอบว่าโฟลเดอร์ยังอยู่และไดรฟ์ที่เก็บโฟลเดอร์ยังเชื่อมต่ออยู่ ระหว่างที่เข้าถึงไม่ได้ จะไม่มีอะไรเปลี่ยนใน journal ของคุณ

linux.copy.solstoneappcouldntsave = แอป solstone บันทึกตำแหน่งที่ทำค้างไว้สำหรับ vault นี้ไม่ได้ ตรวจสอบว่าเครื่องนี้มีพื้นที่ว่าง

linux.copy.solstoneappdidntfind = แอป solstone ไม่พบ vault บนเครื่องนี้ ให้เลือกโฟลเดอร์ของ vault แทน

linux.copy.solstoneapptakesnotesone = แอป solstone รับโน้ตจาก vault หนึ่งแห่งบนเครื่องนี้ โน้ตทั้งหมดจะเข้า journal ของคุณ จากนั้นจะส่งแต่ละโน้ตเมื่อมีการเปลี่ยนแปลง vault ของคุณจะคงเดิม

linux.copy.somenotescouldntgo = ส่งโน้ตบางรายการไปยัง journal ของคุณไม่ได้ แอป solstone จะลองส่งอีกครั้งเมื่อเริ่มทำงานครั้งถัดไป

linux.copy.somethingansweredinsteadjournal = มีบางอย่างตอบกลับแทน journal ของคุณ

linux.copy.somethingansweredthiscomputerat = มีการตอบกลับมายังคอมพิวเตอร์นี้จาก { $address } แต่ไม่ใช่ journal ที่จับคู่ไว้ อาจเป็นอุปกรณ์อื่นที่ใช้ที่อยู่นั้นอยู่ หรือเป็น journal ของคุณ หากรีเซ็ตข้อมูลระบุตัวตนแล้ว หากเครื่องหมายใต้ "สิ่งที่ตอบกลับ" ตรงกับที่ journal ของคุณแสดงตอนนี้ ให้จับคู่คอมพิวเตอร์นี้อีกครั้ง

linux.copy.somethingansweredthiscomputerthrough = มีการตอบกลับมายังคอมพิวเตอร์นี้ผ่านรีเลย์ แต่ไม่ใช่ journal ที่จับคู่ไว้ กรณีนี้ยืนยันได้ไม่แน่ชัดเท่าการเชื่อมต่อโดยตรง

linux.copy.starting = กำลังเริ่ม…

linux.copy.startpaused = เริ่มในสถานะพัก

linux.copy.startthesolstoneapp = เปิดแอป solstone

linux.copy.statusunavailable = ไม่มีข้อมูลสถานะ

linux.copy.syncingjournal = กำลังซิงก์ไปยัง journal ของคุณ…

linux.copy.takestmuxsessionsallit = รับข้อมูลจากเซสชัน { $literal1 } ของคุณ และทั้งหมดจะไปยัง journal ของคุณ ต้องมี { $literal1 } บนคอมพิวเตอร์นี้ ใช้ผ่าน { $literal2 } ได้แม้ไม่มีเดสก์ท็อป

linux.copy.terminal = เทอร์มินัล

linux.copy.thatdoesntmatch = ไม่ตรงกัน

linux.copy.thatfolderisntobsidian = โฟลเดอร์นั้นไม่ใช่ vault ของ { $literal1 } แอป solstone จึงไม่ได้เพิ่ม เลือกโฟลเดอร์ของ vault

linux.copy.thatfoldersnamecan = ใช้ชื่อโฟลเดอร์นั้นเป็นชื่อ vault ใน journal ของคุณไม่ได้ เปลี่ยนชื่อโฟลเดอร์แล้วลองอีกครั้ง

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = แอป solstone อ่านลิงก์จับคู่นั้นไม่ได้ รับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วลองอีกครั้ง

linux.copy.thefolderisntonthiscomputer = โฟลเดอร์ { $folder } ไม่อยู่บนคอมพิวเตอร์นี้แล้ว

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[ตัวอย่างบันทึกระบบถูกจำกัด อาจมีข้อความเพิ่มเติม]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = การจับคู่เปลี่ยนไประหว่างตรวจเครื่องหมาย ตรวจเครื่องหมายปัจจุบันก่อนยืนยัน

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = ช่วงเวลาจับคู่สิ้นสุดแล้ว รับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วลองอีกครั้ง

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = การเปลี่ยน "เฉพาะกิจกรรม" จะมีผลเมื่อแอป solstone เริ่มทำงานครั้งถัดไป

linux.copy.thesolstoneappcannowconnecttoyourjournal = แอป solstone เชื่อมต่อกับ journal ของคุณได้แล้ว

linux.copy.thesolstoneapphasntansweredyetcheckforades = แอป solstone ยังไม่ตอบ ตรวจว่ามีข้อความถามให้แชร์เดสก์ท็อปหรือไม่ แล้วตรวจสอบสถานะ

linux.copy.thesolstoneapprestartedwithyoursavedsettings = แอป solstone เริ่มใหม่โดยใช้การตั้งค่าที่บันทึกแล้ว

linux.copy.thewindowcouldntstartopenxfordetails = เปิดหน้าต่างไม่สำเร็จ เปิด { $path } เพื่อดูรายละเอียด

linux.copy.thewindowcouldntstarttryopeningitagain = เปิดหน้าต่างไม่สำเร็จ ลองเปิดอีกครั้ง

linux.copy.thewindowneedsgtk46ornewercouldntloadits = หน้าต่างต้องใช้ { $literal1 } 4.6 ขึ้นไป โหลดไลบรารีเดสก์ท็อปไม่ได้ เปิด { $path } เพื่อดูรายละเอียด

linux.copy.thisisjournal = นี่คือ journal ของคุณ

linux.copy.thismovessolstonetmuxinto = การดำเนินการนี้จะย้าย solstone สำหรับ { $literal1 } เข้ามาในแอปนี้และหยุดแอปเดิมถาวร สิ่งที่ยังรอจะเข้า journal ของคุณผ่านแอปนี้ สิ่งที่ส่งไม่ได้จะอยู่บนคอมพิวเตอร์นี้ หากแอปนี้ยังไม่ได้จับคู่ แอปจะจับคู่กับ journal ที่ solstone สำหรับ { $literal1 } ใช้อยู่

linux.copy.thisstartsthesolstoneappnowandatsigninopen = แอป solstone จะเริ่มทำงานตอนนี้และเมื่อคุณลงชื่อเข้าใช้ การเปิดหน้าต่างนี้อย่างเดียวจะไม่เริ่มรับข้อมูล

linux.copy.toolargebring = ใหญ่เกินกว่าจะนำเข้าได้

linux.copy.tryagain = ลองอีกครั้ง

linux.copy.turningthisoffstopsbringing = เมื่อปิดแล้ว ระบบจะหยุดรับการเปลี่ยนแปลง สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่ ส่วนที่รอส่งจะอยู่บนเครื่องนี้จนกว่าคุณจะเปิดอีกครั้ง

linux.copy.turnoff = ปิด

linux.copy.unavailable = ใช้งานไม่ได้

linux.copy.updateshow = เมื่อเปิดอัปเดตอัตโนมัติ แอปจะอัปเดตพร้อม journal ของคุณหากตัวติดตั้ง solstone ตั้งค่าทั้งสองอย่างบนคอมพิวเตอร์นี้ มิฉะนั้นให้เรียกใช้ตัวติดตั้ง solstone อีกครั้งด้วย --upgrade

linux.copy.updatesjournalversion = เวอร์ชันของ journal

linux.copy.usethisvault = ใช้ vault นี้

linux.copy.vault = vault

linux.copy.vaultsthiscomputer = vault บนเครื่องนี้

linux.copy.vaultwiththisnameis = มี vault ชื่อนี้อยู่ใน journal ของคุณแล้ว

linux.copy.versionvalue = เวอร์ชันแอป: { $value }

linux.copy.viewdetails = ดูรายละเอียด

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = กำลังรอให้แอป solstone ตอบ หากเดสก์ท็อปถามว่าต้องการแชร์อะไร ให้เลือกที่นั่น

linux.copy.waitingforyoutoconfirmyourjournalsmark = รอให้คุณยืนยันเครื่องหมายของ journal ของคุณ

linux.copy.waitingjournalupdate = กำลังรอการอัปเดต journal

linux.copy.waitingreachjournal = รอเชื่อมต่อกับ journal ของคุณ

linux.copy.waitingtosync = รอซิงก์

linux.copy.waitingvalue = รอซิงก์: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = ที่อยู่เว็บ (เปิดการช่วยการเข้าถึงบนเดสก์ท็อป)

linux.copy.whatanswered = สิ่งที่ตอบกลับ

linux.copy.windowtitles = ชื่อหน้าต่าง

linux.copy.windowtitlesleftoutofdesktopactivity = ชื่อหน้าต่างที่เว้นไว้จากกิจกรรมบนเดสก์ท็อป

linux.copy.yesthisismyjournal = ใช่ นี่คือ journal ของฉัน

linux.copy.your = ของคุณ

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = ระบบจะใช้การจับคู่ปัจจุบันจนกว่าคุณจะยืนยันเครื่องหมายนี้

linux.copy.yourjournalnotsetupyet = journal ของคุณยังไม่ได้ตั้งค่า

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = ยืนยันเครื่องหมายของ journal ของคุณแล้ว แต่เริ่มแอป solstone ใหม่ไม่ได้ ลองอีกครั้ง

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = ยืนยันเครื่องหมายของ journal ของคุณแล้ว แต่แอป solstone ต้องตรวจสอบ ดูรายละเอียดแล้วลองอีกครั้ง

linux.copy.yourjournalsmarkunavailablerightnow = ตอนนี้ยังแสดงเครื่องหมายของ journal ของคุณไม่ได้

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = บันทึกการตั้งค่าแล้ว แต่เริ่มแอป solstone ใหม่ไม่ได้ ลองอีกครั้ง

linux.copy.yoursettingsaresavedrestartthesolstoneappto = บันทึกการตั้งค่าแล้ว เริ่มแอป solstone ใหม่เพื่อใช้การตั้งค่าตอนนี้

linux.copy.yoursettingschangedoutsidethiswindowreadthem = การตั้งค่าเปลี่ยนจากนอกหน้าต่างนี้ อ่านการตั้งค่าอีกครั้งก่อนบันทึก

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = คุณระบุว่าเครื่องหมายนี้ไม่ตรงกับที่ journal ของคุณแสดง ระบบยังใช้การจับคู่ปัจจุบัน ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณ หรือส่งอีเมลถึงเราที่ { $literal1 } เพื่อขอความช่วยเหลือ

linux.desktop.clipboardcommandexitedunsuccessfully = คำสั่งคลิปบอร์ดจบลงโดยไม่สำเร็จ

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = เปิด journal ของคุณไม่ได้ รอให้แอป solstone เชื่อมต่อใหม่ แล้วลองอีกครั้ง

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = คัดลอกไม่ได้ เรียกใช้ `{ $literal1 } about` เพื่อเลือกและคัดลอกข้อมูลเวอร์ชัน

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = คัดลอกไม่ได้หากไม่มี { $value1 } ติดตั้งโปรแกรมนั้น หรือเรียกใช้ `{ $literal1 } about` เพื่อเลือกและคัดลอกข้อมูลเวอร์ชัน

linux.desktop.observercommandmustberoutedbytherunloopowne = คำสั่งตัวรับข้อมูลต้องส่งผ่านตัวควบคุมลูปการทำงาน

linux.doctor.cantreachyourdesktopxlogoutandbackintore = ติดต่อเดสก์ท็อปของคุณไม่ได้ ({ $value1 }) ลงชื่อออกแล้วเข้าใหม่เพื่อกู้คืน

linux.doctor.couldnotreachthesessionbustocheckthepaneli = ติดต่อบัสเซสชันเพื่อตรวจสอบไอคอนบนแผงไม่ได้

linux.doctor.couldnotreadloginsessionsx = อ่านเซสชันการลงชื่อเข้าใช้ไม่ได้: { $error }

linux.doctor.couldnotstarttheprobex = เริ่มการตรวจไม่ได้: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = ยังไม่ได้ตั้งค่า { $literal1 } เริ่ม { $literal2 } จากเซสชันกราฟิก { $literal3 }

linux.doctor.followingsessionxwayland = กำลังใช้เซสชัน { $session } (wayland)

linux.doctor.followingsessionxx11onx = กำลังใช้เซสชัน { $session } (x11 บน { $display })

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 } ต้องใช้ส่วนขยาย เรียกใช้ { $literal2 }

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = เริ่มต้น { $literal1 } ไม่สำเร็จ: { $error } ติดตั้ง { $literal1 } 1.x

linux.doctor.label.desktopsession = เดสก์ท็อปเซสชัน

linux.doctor.label.fail = ไม่ผ่าน

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = ไม่เกี่ยวข้อง

linux.doctor.label.ok = ผ่าน

linux.doctor.label.panelicon = ไอคอนบนแผง

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = ประเภทเซสชัน

linux.doctor.label.synchealth = สถานะการซิงก์

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = เตือน

linux.doctor.label.x11capture = การรับข้อมูลผ่าน x11

linux.doctor.nodesktopsessionofyoursonthis = ไม่มีเดสก์ท็อปเซสชันของคุณบนคอมพิวเตอร์นี้ การรับหน้าจอและเสียงต้องใช้เซสชันนี้

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = ไม่มีเดสก์ท็อปเซสชันของคุณบนคอมพิวเตอร์นี้ การรับหน้าจอและเสียงจะรอให้คุณลงชื่อเข้าใช้ที่เครื่องนี้ (การลงชื่อเข้าใช้จากระยะไกลไม่นับ)

linux.doctor.notapplicablenognomeshellonthesessionbus = ไม่เกี่ยวข้อง (ไม่มี { $literal1 } Shell บนบัสเซสชัน)

linux.doctor.notapplicablenox11display = ไม่เกี่ยวข้อง (ไม่มีจอแสดงผล { $literal1 })

linux.doctor.notapplicablewaylandsession = ไม่เกี่ยวข้อง (เซสชัน wayland)

linux.doctor.notregisterednotneededonx11usingximagesrc = ยังไม่ได้ลงทะเบียน ไม่จำเป็นบน { $literal1 } (ใช้ { $literal2 })

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = ผ่าน{ $ws1 }การลงทะเบียนเบราว์เซอร์{ $ws2 }chrome, chromium, edge และ firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = ผ่าน{ $ws1 }firefox (snap){ $ws2 }ได้รับอนุญาตให้เปิดแอป solstone

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = ผ่าน{ $ws1 }firefox (snap){ $ws2 }จะขอให้คุณอนุญาตให้เปิดแอป solstone หนึ่งครั้ง

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = { $literal1 } ยังไม่ได้ลงทะเบียนบนบัสเซสชัน ติดตั้งหรือเริ่ม { $literal2 }

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = { $literal1 } ลงทะเบียนบนบัสเซสชันแล้ว

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = ใช้ pipewiresrc, vp8enc และ webmmux ได้

linux.doctor.probepanickedinspectservicelogsandretry = การตรวจหยุดเพราะข้อผิดพลาดร้ายแรง ตรวจบันทึกระบบของบริการแล้วลองอีกครั้ง

linux.doctor.pulseaudiocompatibleserverreachable = ติดต่อเซิร์ฟเวอร์ที่รองรับ { $literal1 } ได้

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = ติดต่อเซิร์ฟเวอร์ที่รองรับ { $literal1 } ไม่ได้: { $error } เริ่ม { $literal2 } Pulse หรือ { $literal1 }

linux.doctor.screenaudioanddesktopactivityareoff = การรับหน้าจอ เสียง และกิจกรรมบนเดสก์ท็อปปิดอยู่

linux.doctor.sessionbusprobefailedxstartagraphicalsession = ตรวจบัสเซสชันไม่สำเร็จ: { $error } เริ่มเซสชันกราฟิกและตรวจว่าติดตั้ง { $literal1 } แล้ว

linux.doctor.sessionbusunreachablexstartagraphicalsession = ติดต่อบัสเซสชันไม่ได้: { $error } เริ่มเซสชันกราฟิกและตรวจว่าติดตั้ง { $literal1 } แล้ว

linux.doctor.systemctlusernotreachableruninsideasystemdus = ติดต่อ { $literal1 } ไม่ได้ ให้เรียกใช้จากเซสชันผู้ใช้ systemd

linux.doctor.systemctlusernotreachablexruninsideasystemd = ติดต่อ { $literal1 } ไม่ได้: { $error } ให้เรียกใช้จากเซสชันผู้ใช้ systemd

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = ติดตั้งส่วนขยาย { $literal1 } แล้วแต่ยังปิดอยู่ เรียกใช้ { $literal2 }

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = ส่วนขยาย { $literal1 } เปิดอยู่แต่ยังไม่มีไอคอนบนแผง หากยังไม่ขึ้น ให้ลงชื่อออกแล้วเข้าใหม่

linux.doctor.thepaneliconextensionisinstalledlogoutandba = ติดตั้งส่วนขยายไอคอนบนแผงแล้ว ลงชื่อออกแล้วเข้าใหม่เพื่อให้เสร็จ

linux.doctor.thisdesktopcanshowthepanelicon = เดสก์ท็อปนี้แสดงไอคอนบนแผงได้

linux.doctor.timedoutafter2schecktheuserdbussessionand = หมดเวลาหลัง 2 วินาที ตรวจเซสชัน D-Bus ของผู้ใช้และ { $literal1 }

linux.doctor.unrecognizedsessiontypexwaylandorx11required = ไม่รู้จักเซสชันประเภท "{ $value }" ต้องใช้ { $literal1 } หรือ { $literal2 }

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = เตือน{ $ws1 }การลงทะเบียนเบราว์เซอร์{ $ws2 }ไม่มีหรือล้าสมัยสำหรับ { $value1 } เปิดแอป solstone เพื่อเขียนการลงทะเบียนใหม่

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = เตือน{ $ws1 }chromium (snap){ $ws2 }ติดต่อแอป solstone ไม่ได้ เพราะ chromium แบบ snap เปิดแอปไม่ได้ ให้ใช้ chrome, edge หรือ firefox

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = เตือน{ $ws1 }firefox (snap){ $ws2 }จะขอให้คุณอนุญาตให้เปิดแอป solstone หนึ่งครั้ง doctor อ่านคำตอบของคุณไม่ได้

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = เตือน{ $ws1 }{ $id }{ $ws1 }ติดต่อแอป solstone จากใน flatpak ไม่ได้ ให้ใช้ chrome, edge หรือ firefox ที่ติดตั้งนอก flatpak

linux.doctor.wayland = wayland

linux.doctor.x11randrandximagesrcavailable = ใช้ { $literal1 } RandR และ { $literal2 } ได้

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = ใช้ { $literal1 } RandR ไม่ได้: { $error } ตรวจ { $literal2 } และการรองรับ RandR ของเซิร์ฟเวอร์ X

linux.doctor.x11usingximagesrccapture = x11 (รับข้อมูลผ่าน { $literal1 })

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 } ตรวจว่า { $literal1 } กำลังทำงาน

linux.doctor.xdgsessiontypenotsetwaylandor = ยังไม่ได้ตั้งค่า { $literal1 } ต้องใช้ { $literal2 } หรือ { $literal3 }

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = ไม่พบ { $literal1 } ติดตั้งแพ็กเกจปลั๊กอิน good ของ { $literal2 }

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = เดสก์ท็อปเซสชันของคุณไม่ได้อยู่หน้าจอในขณะนี้ การรับหน้าจอและเสียงจะรอจนกว่าเซสชันนั้นจะแสดงที่หน้าจอ

linux.export.savingfromjournal = กำลังบันทึกสำเนาจาก journal ของคุณ

linux.folders.addfolder = เพิ่มโฟลเดอร์

linux.folders.addfolderplus = + เพิ่มโฟลเดอร์

linux.folders.allfolders = โฟลเดอร์ทั้งหมด

linux.folders.alreadyadded = เพิ่ม { $folder } แล้ว

linux.folders.backfillstatus = ระบบจะประมวลผลวันเก่าหลังจากวันล่าสุด ดูความคืบหน้าได้ใน "สถานะ" ใน journal ของคุณ

linux.folders.bringinmany = นำเข้า { $count } รายการ

linux.folders.bringinolder = นำเข้าไฟล์ก่อนหน้านี้

linux.folders.bringinone = นำเข้า 1 รายการ

linux.folders.cantreadmany = อ่านไฟล์ { $count } ไฟล์ไม่ได้

linux.folders.cantreadone = อ่านไฟล์ 1 ไฟล์ไม่ได้

linux.folders.checkingfolder = กำลังตรวจสอบโฟลเดอร์นี้…

linux.folders.chooseatleastone = เลือกอย่างน้อย 1 ประเภทที่จะนำเข้า

linux.folders.choosefolder = เลือกโฟลเดอร์

linux.folders.cli = โฟลเดอร์: { $state }

linux.folders.estgloss = ไฟล์ที่มีการเปลี่ยนแปลงภายใน 5 นาทีจะอยู่ในช่วงเดียวกัน ไฟล์ที่รับเฉพาะรายละเอียดไม่ใช้งานคิด

linux.folders.estheading = ปริมาณงานโดยประมาณใน journal ของคุณ

linux.folders.estoffline = ดูค่าประมาณไม่ได้ขณะที่ journal ของคุณออฟไลน์ คุณยังยืนยันได้ และไฟล์จะรออยู่บนคอมพิวเตอร์นี้

linux.folders.facetheading = facet (ไม่บังคับ)

linux.folders.facethelpactive = ช่วงใหม่จากโฟลเดอร์นี้จะเข้า { $facet }

linux.folders.facethelpnone = เลือก facet เพื่อให้ทุกช่วงจากโฟลเดอร์นี้เข้า facet นั้น

linux.folders.facethelpsetup = ทุกช่วงจากโฟลเดอร์นี้จะเข้า { $facet }

linux.folders.facetjournalupdate = อัปเดต journal ของคุณเพื่อเลือก facet

linux.folders.facetnone = ไม่มี

linux.folders.facetoffline = ใช้ facet ไม่ได้ขณะที่ journal ของคุณออฟไลน์

linux.folders.facetunpaired = เชื่อมต่อกับ journal เพื่อเลือก facet

linux.folders.fallbackmany = เพิ่มเนื้อหาจากไฟล์ { $count } ไฟล์ไม่ได้ จึงรับเฉพาะรายละเอียด

linux.folders.fallbackone = เพิ่มเนื้อหาจากไฟล์ 1 ไฟล์ไม่ได้ จึงรับเฉพาะรายละเอียด

linux.folders.finishsetup = ตั้งค่า { $folder } ให้เสร็จ

linux.folders.intro = เมื่อเปิดใช้ แอป solstone จะรับการเปลี่ยนแปลงจากโฟลเดอร์ที่คุณเลือกและเพิ่มลงใน journal ของคุณเป็นช่วงละ 5 นาที

linux.folders.journalupdate = กำลังรอการอัปเดต journal การเปลี่ยนแปลงจะรออยู่บนคอมพิวเตอร์นี้

linux.folders.kind.documents.desc = PDF และเอกสารขนาดยาว ฉบับแก้ไขจะเข้ามาเมื่อไม่มีการบันทึกเป็นเวลา 1 ชั่วโมง

linux.folders.kind.documents = เอกสาร

linux.folders.kind.notes.desc = โน้ต markdown และโน้ตข้อความ ระบบจะรับการเปลี่ยนแปลงเมื่อคุณแก้ไข

linux.folders.kind.notes = โน้ต

linux.folders.kind.other.desc = ตัวติดตั้ง ไฟล์เสียง วิดีโอ และไฟล์อื่น ๆ ระบบจะรับเฉพาะชื่อ ขนาด และรายละเอียดไฟล์ โดยไม่รับเนื้อหาไฟล์

linux.folders.kind.other = ไฟล์อื่น (เฉพาะชื่อและรายละเอียด)

linux.folders.kind.photos.desc = ภาพถ่ายและรูปภาพอื่น ๆ

linux.folders.kind.photos = รูปภาพ

linux.folders.kind.screenshots.desc = ภาพหน้าจอที่บันทึกไว้ในโฟลเดอร์นี้

linux.folders.kind.screenshots = ภาพหน้าจอ

linux.folders.kind.transcripts.desc = คำบรรยายและข้อความถอดเสียงที่บันทึกไว้

linux.folders.kind.transcripts = ข้อความถอดเสียง

linux.folders.kindsgoingforward = การเปลี่ยนประเภทไฟล์จะมีผลต่อจากนี้ สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่

linux.folders.label = โฟลเดอร์

linux.folders.many = { $count } โฟลเดอร์

linux.folders.missing = { $folder } ไม่อยู่บนคอมพิวเตอร์นี้แล้ว

linux.folders.mount.confirmaction = อ่านจากไดรฟ์ที่เมานต์นี้

linux.folders.mount.confirmempty = ตัวเลือกนี้จะให้แอป solstone อ่านไฟล์ในโฟลเดอร์นี้จากไดรฟ์ที่เมานต์นี้ตามตัวเลือกของคุณ ซึ่งอาจดาวน์โหลดไฟล์ผ่านเครือข่าย แล้วเพิ่มไฟล์ที่ตรงเงื่อนไขลงใน journal ของคุณ แอปจะอ่านเฉพาะไฟล์ที่อาจตรงกับประเภทและช่วงเวลาที่คุณเลือก โดยอ่านทีละไม่กี่ไฟล์ แอป solstone จะนำสำเนาชั่วคราวแต่ละไฟล์ออกทันทีที่ไฟล์อยู่ใน journal ของคุณ สำเนาที่ระบบเมานต์แคชไว้จะยังอยู่จนกว่าระบบนั้นจะล้างแคช

linux.folders.mount.confirmsize = { $count ->
       *[other] ตัวเลือกนี้จะให้แอป solstone อ่านไฟล์ { $formatted } ไฟล์ (ประมาณ { $size }) จากไดรฟ์ที่เมานต์นี้ ซึ่งอาจดาวน์โหลดไฟล์ผ่านเครือข่าย แล้วเพิ่มไฟล์ที่ตรงเงื่อนไขลงใน journal ของคุณ แอปจะอ่านเฉพาะไฟล์ที่อาจตรงกับประเภทและช่วงเวลาที่คุณเลือก โดยอ่านทีละไม่กี่ไฟล์ แอป solstone จะนำสำเนาชั่วคราวแต่ละไฟล์ออกทันทีที่ไฟล์อยู่ใน journal ของคุณ สำเนาที่ระบบเมานต์แคชไว้จะยังอยู่จนกว่าระบบนั้นจะล้างแคช
    }

linux.folders.mount.confirmtitle = อ่านไฟล์จากไดรฟ์ที่เมานต์นี้ไหม?

linux.folders.mount.heading = ไฟล์บนไดรฟ์ที่เมานต์นี้

linux.folders.mount.holdbackoff = { $count ->
       *[other] ไฟล์ { $formatted } ไฟล์ ({ $size }) กำลังรอลองอีกครั้งหลังเกิดข้อผิดพลาดในการอ่าน
    }

linux.folders.mount.holdmetered = { $count ->
       *[other] ไฟล์ { $formatted } ไฟล์ ({ $size }) กำลังรอการเชื่อมต่อที่ไม่คิดค่าบริการตามปริมาณข้อมูล
    }

linux.folders.mount.holdpowersaver = { $count ->
       *[other] ไฟล์ { $formatted } ไฟล์ ({ $size }) กำลังรอจนกว่าจะปิดโหมดประหยัดพลังงาน
    }

linux.folders.mount.holdsleeping = { $count ->
       *[other] ไฟล์ { $formatted } ไฟล์ ({ $size }) กำลังรอจนกว่าคอมพิวเตอร์นี้จะตื่นจากโหมดพัก
    }

linux.folders.mount.offnote = การอ่านไฟล์จากไดรฟ์ที่เมานต์อาจดาวน์โหลดไฟล์ผ่านเครือข่าย แอป solstone จึงยังไม่อ่านไฟล์จากไดรฟ์นี้จนกว่าคุณจะเปิดใช้

linux.folders.mount.onnote = ระบบจะอ่านเฉพาะไฟล์ที่อาจตรงกับประเภทและช่วงเวลาที่คุณเลือก โดยอ่านทีละไม่กี่ไฟล์ สำเนาที่ระบบเมานต์แคชไว้จะยังอยู่จนกว่าระบบนั้นจะล้างแคช

linux.folders.mount.previewoff = { $count ->
       *[other] ไฟล์ { $formatted } ไฟล์ ({ $size }) บนไดรฟ์ที่เมานต์นี้ยังนำเข้าไม่ได้ เพราะปิดการอ่านจากไดรฟ์นี้อยู่
    }

linux.folders.mount.previewon = { $count ->
       *[other] รวมไฟล์ { $formatted } ไฟล์ ({ $size }) ที่จะอ่านจากไดรฟ์ที่เมานต์นี้
    }

linux.folders.mount.reading = { $count ->
       *[other] กำลังอ่านไฟล์ { $formatted } ไฟล์ ({ $size }) จากไดรฟ์ที่เมานต์นี้
    }

linux.folders.mount.toggle = อ่านไฟล์จากไดรฟ์ที่เมานต์นี้

linux.folders.mount.waitingoff = { $count ->
       *[other] ไฟล์ { $formatted } ไฟล์ ({ $size }) กำลังรอเพราะปิดการอ่านจากไดรฟ์ที่เมานต์นี้อยู่
    }

linux.folders.needattentionmany = ต้องตรวจสอบ { $count } โฟลเดอร์

linux.folders.norepeat = รายการที่อยู่ใน journal ของคุณแล้วจะไม่ถูกนำเข้าซ้ำ

linux.folders.nothinguntilconfirm = แอปจะไม่รับข้อมูลจากโฟลเดอร์นี้จนกว่าคุณจะยืนยัน

linux.folders.off = โฟลเดอร์นี้ปิดอยู่ สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่

linux.folders.oneintro = เมื่อเปิดใช้ แอป solstone จะรับการเปลี่ยนแปลงจาก { $folder } และเพิ่มลงใน journal ของคุณเป็นช่วงละ 5 นาที

linux.folders.openfolder = เปิด { $folder }

linux.folders.otheroff = ไฟล์จะเข้า journal ของคุณเฉพาะประเภทที่เลือก หากไฟล์ประเภทนั้นใหญ่เกินไปหรืออ่านไม่ได้ จะส่งเฉพาะชื่อและรายละเอียด

linux.folders.otheron = ไฟล์นอกประเภทที่คุณเลือก รวมถึงไฟล์ประเภทที่ไม่รู้จัก จะส่งเฉพาะชื่อและรายละเอียดเข้า journal ของคุณ ไฟล์ประเภทที่เลือกแต่มีขนาดใหญ่เกินไปหรืออ่านไม่ได้ ก็จะส่งเฉพาะชื่อและรายละเอียดเช่นกัน

linux.folders.overlapbody = ไฟล์ในทั้งสองตำแหน่งอาจเข้า journal ของคุณซ้ำ คุณเลือกโฟลเดอร์อื่นหรือใช้โฟลเดอร์นี้ต่อได้

linux.folders.overlapchoose = เลือกโฟลเดอร์อื่น

linux.folders.overlapoverride = ใช้โฟลเดอร์นี้ต่อ

linux.folders.pausedcomputer = การเปลี่ยนแปลงจะรออยู่บนคอมพิวเตอร์นี้

linux.folders.pausedfolder = คุณพักการซิงก์โฟลเดอร์นี้ไว้ การเปลี่ยนแปลงจะรออยู่บนคอมพิวเตอร์นี้จนกว่าคุณจะให้ซิงก์ต่อ

linux.folders.preview = ตัวอย่าง

linux.folders.previewfailed = อ่านโฟลเดอร์นี้เพื่อนับรายการข้างในไม่ได้

linux.folders.previewzero = เลือกรายการที่มีอยู่ 0 รายการ

linux.folders.refused = แอป solstone เปิดโฟลเดอร์นี้ไม่ได้ เลือกโฟลเดอร์อื่น

linux.folders.remove = นำโฟลเดอร์ออก

linux.folders.removebody = จะไม่มีอะไรจากโฟลเดอร์นี้เข้า journal ของคุณอีก สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่ และจะไม่มีอะไรใน { $folder } เปลี่ยนแปลง

linux.folders.removeheading = นำ { $folder } ออกจากแอป solstone ไหม?

linux.folders.scopenote = รวมโฟลเดอร์ย่อย ไฟล์ที่ยังดาวน์โหลดไม่เสร็จจะรอจนกว่าจะดาวน์โหลดเสร็จ ระบบจะข้ามไฟล์ที่ซ่อนอยู่

linux.folders.startfromtoday = เริ่มตั้งแต่วันนี้

linux.folders.stays = สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่แม้คุณจะลบไฟล์จากโฟลเดอร์ พัก หรือปิดการตั้งค่านี้

linux.folders.two = { $first }, { $second }

linux.folders.unmounted = { $folder } ไม่ได้เมานต์อยู่ในขณะนี้

linux.folders.unpaired = การเปลี่ยนแปลงจะรออยู่บนคอมพิวเตอร์นี้จนกว่าคุณจะเชื่อมต่อ journal

linux.folders.unreadable = อ่าน { $folder } ไม่ได้

linux.folders.waiting = รอซิงก์ { $count } รายการ

linux.folders.whatcomesin = ข้อมูลที่จะรับ

linux.health.idleconfirmingwithyourjournal = ไม่ได้ใช้งาน · กำลังยืนยันกับ journal ของคุณ

linux.health.idleconnected = ไม่ได้ใช้งาน · เชื่อมต่อแล้ว

linux.health.idleconnecting = ไม่ได้ใช้งาน · กำลังเชื่อมต่อ

linux.health.idleconnectionunavailableheldonthisdevice = ไม่ได้ใช้งาน · เชื่อมต่อไม่ได้ (เก็บไว้บนอุปกรณ์นี้)

linux.health.idleconnectionunavailableheldonthisdevice2 = ไม่ได้ใช้งาน · เชื่อมต่อไม่ได้ เก็บไว้บนอุปกรณ์นี้

linux.health.idlenostatus = ไม่ได้ใช้งาน · ไม่มีสถานะ

linux.health.idleofflineheldonthisdevice = ไม่ได้ใช้งาน · ออฟไลน์ (เก็บไว้บนอุปกรณ์นี้)

linux.health.idleofflineheldonthisdevice2 = ไม่ได้ใช้งาน · ออฟไลน์ เก็บไว้บนอุปกรณ์นี้

linux.health.idlepairagain = ไม่ได้ใช้งาน · จับคู่อีกครั้ง

linux.health.idlepairingnotsaved = ไม่ได้ใช้งาน · ไม่ได้บันทึกการจับคู่

linux.health.idlepairingrequired = ไม่ได้ใช้งาน · ต้องจับคู่

linux.health.idlepairingunsafe = ไม่ได้ใช้งาน · การจับคู่ไม่ปลอดภัย

linux.health.idlesyncing = ไม่ได้ใช้งาน · กำลังซิงก์

linux.health.idlesyncuptodate = ไม่ได้ใช้งาน · ซิงก์ครบแล้ว

linux.health.idleupdaterequired = ไม่ได้ใช้งาน · ต้องอัปเดต

linux.health.journalmark = journal ของคุณ:{ $ws1 }{ $paired }

linux.health.markclaim = { $spoken }{ $ws1 }({ $claim })

linux.health.markclaimed = อีกฝั่งระบุมา แต่ยังไม่ได้ยืนยัน

linux.health.n0pending = รออยู่ 0 รายการ

linux.health.noidentitypresented = ไม่ได้แสดงข้อมูลระบุตัวตน

linux.health.onconfirmingwithyourjournal = เปิดอยู่ · กำลังยืนยันกับ journal ของคุณ

linux.health.onconnected = เปิดอยู่ · เชื่อมต่อแล้ว

linux.health.onconnecting = เปิดอยู่ · กำลังเชื่อมต่อ

linux.health.onconnectionunavailableheldonthisdevice = เปิดอยู่ · เชื่อมต่อไม่ได้ (เก็บไว้บนอุปกรณ์นี้)

linux.health.onconnectionunavailableheldonthisdevice2 = เปิดอยู่ · เชื่อมต่อไม่ได้ เก็บไว้บนอุปกรณ์นี้

linux.health.onnostatus = เปิดอยู่ · ไม่มีสถานะ

linux.health.onofflineheldonthisdevice = เปิดอยู่ · ออฟไลน์ (เก็บไว้บนอุปกรณ์นี้)

linux.health.onofflineheldonthisdevice2 = เปิดอยู่ · ออฟไลน์ เก็บไว้บนอุปกรณ์นี้

linux.health.onpairagain = เปิดอยู่ · จับคู่อีกครั้ง

linux.health.onpairingnotsaved = เปิดอยู่ · ไม่ได้บันทึกการจับคู่

linux.health.onpairingrequired = เปิดอยู่ · ต้องจับคู่

linux.health.onpairingunsafe = เปิดอยู่ · การจับคู่ไม่ปลอดภัย

linux.health.onsyncing = เปิดอยู่ · กำลังซิงก์

linux.health.onsyncuptodate = เปิดอยู่ · ซิงก์ครบแล้ว

linux.health.onupdaterequired = เปิดอยู่ · ต้องอัปเดต

linux.health.pendingunconfirmed = รายการที่รอยังไม่ยืนยัน

linux.health.sighting = { $header }:{ $ws1 }สิ่งที่ตอบกลับ:{ $ws2 }{ $answer }{ $ws3 }{ $paired }{ $footer }

linux.health.syncconfirmingwithyourjournal = ซิงก์: กำลังยืนยันกับ journal ของคุณ

linux.health.syncconnecteduptodate = ซิงก์: เชื่อมต่อและซิงก์ครบแล้ว

linux.health.syncconnecting = ซิงก์: กำลังเชื่อมต่อ

linux.health.syncconnectingwaitwhilethisdeviceconnectstoy = ซิงก์: กำลังเชื่อมต่อ รอให้อุปกรณ์นี้เชื่อมต่อกับ journal ของคุณ

linux.health.syncconnectionunavailableheldonthisdevice = ซิงก์: เชื่อมต่อไม่ได้ เก็บไว้บนอุปกรณ์นี้

linux.health.syncconnectionunavailableheldonthisdevicerest = ซิงก์: เชื่อมต่อไม่ได้ ข้อมูลยังอยู่บนอุปกรณ์นี้ เริ่มแอป solstone ใหม่ หากยังเป็นอยู่ ให้จับคู่อุปกรณ์นี้อีกครั้ง

linux.health.syncconnectionunavailablerestartthesolstoneapp = ซิงก์: เชื่อมต่อไม่ได้ เริ่มแอป solstone ใหม่ หากยังเป็นอยู่ ให้จับคู่อุปกรณ์นี้อีกครั้ง

linux.health.synchealthconnectingwaitwhilethisdeviceconnec = สถานะการซิงก์: กำลังเชื่อมต่อ รอให้อุปกรณ์นี้เชื่อมต่อกับ journal ของคุณ

linux.health.synchealthconnectionunavailablerestartthesolst = สถานะการซิงก์: เชื่อมต่อไม่ได้ เริ่มแอป solstone ใหม่ หากยังเป็นอยู่ ให้จับคู่อุปกรณ์นี้อีกครั้ง

linux.health.synchealthofflineheldonthisdevicewillretry = สถานะการซิงก์: ออฟไลน์ ข้อมูลยังอยู่บนอุปกรณ์นี้ ระบบจะลองอีกครั้ง

linux.health.synchealthpairingnotsavedfixthisdevicespair = สถานะการซิงก์: ไม่ได้บันทึกการจับคู่ แก้สิทธิ์การจับคู่ของอุปกรณ์นี้ แล้วเริ่มแอป solstone ใหม่

linux.health.synchealthpairingunsaferepairthisdevicespair = สถานะการซิงก์: การจับคู่ไม่ปลอดภัย แก้การจับคู่ของอุปกรณ์นี้แล้วเริ่มแอป solstone ใหม่

linux.health.synchealthpairthisdevicewithyourjournal = สถานะการซิงก์: จับคู่อุปกรณ์นี้กับ journal ของคุณ

linux.health.synchealthpairthisdevicewithyourjournalagain = สถานะการซิงก์: จับคู่อุปกรณ์นี้กับ journal ของคุณอีกครั้ง

linux.health.synchealthupdaterequiredupdatethesolstoneapp = สถานะการซิงก์: ต้องอัปเดตแอป solstone

linux.health.synchealthwaitwhilethisdeviceconfirmswithyou = สถานะการซิงก์: รอให้อุปกรณ์นี้ยืนยันกับ journal ของคุณ

linux.health.synchealthyourjournalisreceivingnotconfirmed = สถานะการซิงก์: กำลังซิงก์ journal ของคุณยังไม่ได้ยืนยัน

linux.health.syncingfallback = กำลังซิงก์…

linux.health.syncnostatus = ซิงก์: ไม่มีสถานะ

linux.health.syncnostatusfromthesolstoneapprightnow = ซิงก์: ตอนนี้ไม่มีสถานะจากแอป solstone

linux.health.syncnostatusthesolstoneappisnotrunningorha = ซิงก์: ไม่มีสถานะ แอป solstone ไม่ได้ทำงานหรือยังไม่มีสถานะ

linux.health.syncofflineheldonthisdevicewillretry = ซิงก์: ออฟไลน์ ข้อมูลยังอยู่บนอุปกรณ์นี้ ระบบจะลองอีกครั้ง

linux.health.syncofflinewillretry = ซิงก์: ออฟไลน์ ระบบจะลองอีกครั้ง

linux.health.syncpairagain = ซิงก์: จับคู่อีกครั้ง

linux.health.syncpairagainpairthisdevicewithyourjournala = ซิงก์: จับคู่อีกครั้ง จับคู่อุปกรณ์นี้กับ journal ของคุณอีกครั้ง

linux.health.syncpairingnotsaved = ซิงก์: ไม่ได้บันทึกการจับคู่

linux.health.syncpairingnotsavedfixthisdevicespairingper = ซิงก์: ไม่ได้บันทึกการจับคู่ แก้สิทธิ์การจับคู่ของอุปกรณ์นี้ แล้วเริ่มแอป solstone ใหม่

linux.health.syncpairingrequired = ซิงก์: ต้องจับคู่

linux.health.syncpairingrequiredpairthisdevicewithyourjou = ซิงก์: ต้องจับคู่ จับคู่อุปกรณ์นี้กับ journal ของคุณ

linux.health.syncpairingunsafe = ซิงก์: การจับคู่ไม่ปลอดภัย

linux.health.syncpairingunsaferepairthisdevicespairingand = ซิงก์: การจับคู่ไม่ปลอดภัย แก้การจับคู่ของอุปกรณ์นี้แล้วเริ่มแอป solstone ใหม่

linux.health.syncpairthisdevicewithyourjournal = ซิงก์: จับคู่อุปกรณ์นี้กับ journal ของคุณ

linux.health.syncpairthisdevicewithyourjournalagain = ซิงก์: จับคู่อุปกรณ์นี้กับ journal ของคุณอีกครั้ง

linux.health.syncprogress = ซิงก์: { $progress }

linux.health.syncsyncingyourjournalisreceivingnotconfirmed = ซิงก์: กำลังซิงก์ journal ของคุณยังไม่ได้ยืนยัน

linux.health.syncupdaterequiredupdatethesolstoneapp = ซิงก์: ต้องอัปเดตแอป solstone

linux.health.syncupdatethesolstoneapp = ซิงก์: อัปเดตแอป solstone

linux.health.syncuptodate = ซิงก์: ซิงก์ครบแล้ว

linux.health.syncwaitwhilethisdeviceconfirmswithyourjourn = ซิงก์: รอให้อุปกรณ์นี้ยืนยันกับ journal ของคุณ

linux.health.syncwaitwhilethisdeviceconnectstoyourjournal = ซิงก์: รอให้อุปกรณ์นี้เชื่อมต่อกับ journal ของคุณ

linux.health.thesolstoneappisnotrunningorhasnostatusyet = แอป solstone ไม่ได้ทำงานหรือยังไม่มีสถานะ

linux.health.unknownjournalseenatx = พบ journal ที่ไม่รู้จักที่ { $address }

linux.health.unknownjournalseenthroughtherelay = พบ journal ที่ไม่รู้จักผ่านรีเลย์

linux.health.uptodateat = สถานะการซิงก์: ซิงก์ครบแล้วเมื่อ { $timestamp }

linux.health.waitingforyoutoconfirmyourjournalsmarknothi = กำลังรอให้คุณยืนยันเครื่องหมายของ journal ของคุณ สิ่งที่รอจะยังไม่เข้า journal ของคุณจนกว่าคุณจะยืนยัน{ $ws1 }เมื่อพร้อม ให้เรียกใช้: { $literal2 }

linux.home.addmoresub = คอมพิวเตอร์นี้ journal ของคุณ รายการนำเข้า

linux.home.discoverynotnow = ไว้ทีหลัง

linux.home.discoveryobsidianheading = พบบนคอมพิวเตอร์นี้: Obsidian

linux.home.discoveryobsidianmany = {
    $count ->
   *[other] พบ vault จำนวน { $display } แห่ง เลือก 1 แห่งเพื่อนำโน้ตเข้า journal ของคุณ
}

linux.home.discoveryobsidianone = ตั้งค่า Obsidian เพื่อนำโน้ตจาก { $vault } เข้า journal ของคุณ

linux.home.discoveryturnon = ตั้งค่า

linux.import.allhistory = ประวัติการนำเข้าทั้งหมดใน journal ของคุณ

linux.import.attention = ต้องตรวจสอบ

linux.import.cancel.a11y = ยกเลิก { $name }

linux.import.cannotconvert = อุปกรณ์นี้แปลงรูปภาพนี้ไม่ได้

linux.import.checkingdetail = กำลังตรวจสอบไฟล์ที่ส่งครบแล้ว

linux.import.checkingfile = กำลังตรวจสอบไฟล์

linux.import.delivered = ส่งถึง journal ของคุณแล้ว

linux.import.expired = หมดอายุ

linux.import.explanation = เพิ่มไฟล์ที่คุณเลือกที่นี่หรือลากมาวางบนหน้าต่างนี้ journal ของคุณจะระบุชนิดไฟล์

linux.import.explanationnodrop = เพิ่มไฟล์ที่คุณเลือกที่นี่ journal ของคุณจะระบุว่าเป็นไฟล์อะไร

linux.import.filekind = journal ของคุณรับไฟล์ประเภทนี้ไม่ได้

linux.import.filemissing = ไม่พบสำเนาบนอุปกรณ์นี้

linux.import.filenotread = อ่านรายการนี้ไม่ได้ เพิ่มอีกครั้ง

linux.import.filetoolarge = ไฟล์ใหญ่เกินกว่าที่ journal ของคุณจะรับได้

linux.import.fileunreadable = อ่านสำเนาบนอุปกรณ์นี้ไม่ได้แล้ว นำออกแล้วเลือกไฟล์อีกครั้ง

linux.import.held = ตอนนี้ยังไม่ส่งเข้า journal ของคุณ ดูเหตุผลได้ในแต่ละรายการ

linux.import.integritymismatch = ไฟล์ที่ได้รับไม่สมบูรณ์ ลองส่งอีกครั้ง

linux.import.inyourjournalrel = ส่งถึง journal ของคุณแล้ว · { $when }

linux.import.journalrefusal = journal ของคุณรับรายการนี้ไม่ได้

linux.import.moreimports = นำเข้าเพิ่มเติม

linux.import.moreimportssub = คู่มือ ตัวเลือก และประวัติการนำเข้าใน journal ของคุณ

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = พื้นที่บนอุปกรณ์นี้ไม่พอ

linux.import.nospacejournal = ตอนนี้พื้นที่ไม่พอสำหรับไฟล์ขนาด { $total } เพิ่มพื้นที่ว่างในที่จัดเก็บ journal ของคุณหรือยกเลิกรายการนำเข้าที่ยังไม่เสร็จ แล้วลองอีกครั้ง

linux.import.nothingwassaved = ไม่ได้บันทึกอะไรบนอุปกรณ์นี้

linux.import.nothingyet = ยังไม่มีรายการ

linux.import.pairagain = journal ของคุณหยุดรับข้อมูลจากอุปกรณ์นี้ รายการนำเข้าจะรอที่นี่จนกว่าจะจับคู่อีกครั้ง

linux.import.paused = พักอยู่

linux.import.pauseddetail = พักที่ { $sent } จาก { $total } จะทำต่อจากจุดนี้เมื่อ journal ของคุณพร้อม

linux.import.progressof = { $sent } จาก { $total }

linux.import.progresspercent = { $sent } จาก { $total } ({ $percent }%)

linux.import.readytoreview = พร้อมให้ตรวจทาน

linux.import.recentrow.a11y = { $name } ส่งถึง journal ของคุณแล้ว { $when } เปิดใน journal ของคุณ

linux.import.remove.a11y = นำ { $name } ออก

linux.import.removeerror = นำรายการนี้ออกไม่ได้ ลองอีกครั้ง

linux.import.removereadytoreview = การดำเนินการนี้จะนำสำเนาบนอุปกรณ์นี้ออก สำเนาที่รออยู่ใน journal ของคุณจะยังอยู่จนกว่าคุณจะละทิ้งหรือจนกว่าจะหมดอายุ

linux.import.resumingfrom = กำลังส่งต่อ จุดที่ส่งแล้วคือ { $sent } จาก { $total }

linux.import.reviewdetail = เก็บไว้ใน journal ของคุณแล้ว ดูตัวอย่างและยืนยันเพื่อเริ่ม

linux.import.reviewdetailhour = เก็บไว้ใน journal ของคุณแล้ว ตรวจทานภายใน 1 ชั่วโมงก่อนที่ journal ของคุณจะนำสำเนาที่รออยู่ออก

linux.import.reviewexpireddetail = สำเนาที่รออยู่ใน journal ของคุณหมดอายุแล้ว อุปกรณ์นี้ยังเก็บไฟล์ไว้

linux.import.reviewinjournal.a11y = ตรวจทาน { $name } ใน journal ของคุณ

linux.import.reviewinjournal = ตรวจทานใน journal ของคุณ

linux.import.saved = เก็บไว้บนอุปกรณ์นี้แล้ว { $count } รายการ

linux.import.saving = กำลังเก็บไว้บนอุปกรณ์นี้: { $saved } จาก { $total }

linux.import.sendagain.a11y = ส่ง { $name } อีกครั้งเพื่อตรวจทาน

linux.import.sendagain = ส่งอีกครั้งเพื่อตรวจทาน

linux.import.sending = กำลังส่ง

linux.import.sendingellipsis = กำลังส่งเข้า journal ของคุณ…

linux.import.sendingtojournal = กำลังส่งไปยัง journal ของคุณ

linux.import.sizebytes = { $size } B

linux.import.sizegb = { $size } GB

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.stageddays = {
    $count ->
   *[other] { $display } วัน พร้อมให้ตรวจทานใน journal ของคุณ
}

linux.import.stagedfallback = พร้อมให้ตรวจทานใน journal ของคุณ

linux.import.stagedfile = { $file } พร้อมให้ตรวจทานใน journal ของคุณ

linux.import.stagedthoughts = {
    $count ->
   *[other] { $display } งานคิด พร้อมให้ตรวจทานใน journal ของคุณ
}

linux.import.stagedthoughtsdays = {
    $thoughts ->
   *[other] { $thoughtsDisplay } งานคิด ครอบคลุม { $days ->
       *[other] { $daysDisplay } วัน
    } พร้อมให้ตรวจทานใน journal ของคุณ
}

linux.import.statusneedsyou = ต้องตรวจสอบรายการนำเข้า

linux.import.statusneedsyousub = เปิด "นำเข้า" เพื่อดูเหตุผล

linux.import.statusreadytoreview = { $count ->
       *[other] รายการนำเข้าพร้อมให้ตรวจทาน { $display } รายการ
    }

linux.import.statusreadytoreviewsub = เปิด "นำเข้า" เพื่อตรวจทานและเริ่ม

linux.import.statusrow.a11y = นำเข้า { $detail }

linux.import.steperror = ทำขั้นตอนนี้ไม่สำเร็จ ลองอีกครั้ง

linux.import.storeerror = อ่านรายการนำเข้าบนคอมพิวเตอร์เครื่องนี้ไม่ได้ ยังไม่มีรายการใดถูกนำออก

linux.import.tile.a11y = นำเข้า { $state }: { $detail }

linux.import.trynow.a11y = ลอง { $name } ตอนนี้

linux.import.uploadexpired = journal ของคุณไม่มีรายการนำเข้าที่ยังไม่เสร็จรายการนี้แล้ว ลองอีกครั้งเพื่อเริ่มใหม่

linux.import.waitforjournal = รายการนำเข้าจะรออยู่บนอุปกรณ์นี้จนกว่าคุณจะเชื่อมต่อกับ journal

linux.import.waitformark = รายการนำเข้าจะรอจนกว่าคุณจะยืนยันเครื่องหมายของ journal ของคุณ

linux.import.waitforupdate = รายการนำเข้าจะรอจนกว่า journal ของคุณจะได้รับการอัปเดต

linux.import.waiting = กำลังรอ

linux.import.waitingdetail = รอส่งเข้า journal ของคุณ

linux.import.waitingforjournal = รอส่งไปยัง journal ของคุณ

linux.import.waitingforjournalshort = กำลังรอ journal ของคุณ

linux.import.waitingforyourreview = รอให้คุณตรวจทาน

linux.import.waitingreconnect = กำลังรอให้ journal ของคุณเชื่อมต่ออีกครั้ง

linux.journalmark.journal = journal: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = journal: journal ของคุณ

linux.journalmark.journalnotpaired = journal: ยังไม่ได้จับคู่

linux.journalmark.journalsmarkunavailableright = เครื่องหมายของ journal ของคุณ: ตอนนี้ยังแสดงไม่ได้

linux.journalmark.markwordsyougavedon = คำที่คุณป้อนไม่ตรงกับเครื่องหมายของ journal จึงไม่ได้จับคู่คอมพิวเตอร์นี้ ตรวจคำ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณ แล้วจับคู่อีกครั้ง

linux.journalmark.markwordsyougavedon2 = คำที่คุณป้อนไม่ตรงกับเครื่องหมายของ journal

linux.journalmark.notchangedcurrentpairingstays = ไม่มีการเปลี่ยนแปลง ระบบยังใช้การจับคู่ปัจจุบัน ไม่มีข้อมูลที่คอมพิวเตอร์นี้เก็บไว้ถูกส่งไปยัง journal นั้นผ่านลิงก์นี้

linux.journalmark.notpairedgetfreshpairing = ยังไม่ได้จับคู่ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วจับคู่คอมพิวเตอร์นี้

linux.journalmark.pairingcancelledcurrentpairingstays = ยกเลิกการจับคู่แล้ว ระบบยังใช้การจับคู่ปัจจุบัน

linux.journalmark.pairingcancelledgetfreshpairing = ยกเลิกการจับคู่แล้ว ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณและจับคู่อีกครั้งเมื่อพร้อม

linux.journalmark.pastepairinglinkfromjournal = วางลิงก์จับคู่จาก journal ของคุณ แล้วกด Enter:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = ตั้งค่าไม่สำเร็จ ลิงก์จับคู่ใช้ไม่ได้

linux.journalmark.yousaidthismarkdoesn = คุณระบุว่าเครื่องหมายนี้ไม่ตรงกับที่ journal ของคุณแสดง คอมพิวเตอร์นี้จึงไม่ได้จับคู่ คุณอาจวางลิงก์ผิดหรือมีบางอย่างผิดปกติ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วจับคู่อีกครั้ง หรือส่งอีเมลถึงเราที่ { $literal1 } เพื่อขอความช่วยเหลือ

linux.metadata.autostartcomment = แอป solstone รับสิ่งที่คุณแชร์กับแอป และทั้งหมดจะไปยัง journal ของคุณ

linux.metadata.autostartname = แอป solstone

linux.metadata.gnomedescription = ตัวช่วยกิจกรรมบนเดสก์ท็อปสำหรับ { $command }

linux.metadata.gnomename = ตัวช่วยกิจกรรมของ solstone

linux.metadata.kwindescription = ตัวช่วยกิจกรรม KWin สำหรับ { $command }

linux.metadata.kwinname = ตัวช่วยกิจกรรมของ solstone

linux.metadata.name = solstone

linux.metadata.packagedescription = แอป solstone สำหรับ linux รับหน้าจอและเสียงที่คุณแชร์กับแอป และทั้งหมดจะไปยัง journal ของคุณ

linux.metadata.packagesummary = แอป solstone สำหรับ linux: สิ่งที่คุณแชร์จะไปยัง journal ของคุณ

linux.metadata.service = แอป solstone สำหรับ linux

linux.notification.copied = คัดลอกแล้ว

linux.notification.screenelementsmissing = เริ่มรับข้อมูลหน้าจอไม่ได้: { $literal1 } ไม่มี { $elements } ติดตั้งปลั๊กอิน { $literal2 }, good และ base ของ { $literal1 } ผ่านตัวจัดการแพ็กเกจ แล้วเลือก "ลองอีกครั้ง" ในหน้าหน้าจอ

linux.notification.screenelementsmissingx11 = เริ่มรับข้อมูลหน้าจอไม่ได้: { $literal1 } ไม่มี { $elements } ติดตั้งปลั๊กอิน good และ base ของ { $literal1 } ผ่านตัวจัดการแพ็กเกจ แล้วเลือก "ลองอีกครั้ง" ในหน้าหน้าจอ

linux.pair.cancel = ยกเลิก

linux.pair.continue = ดำเนินการต่อ

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = อีกขั้นเดียว: ตรวจเครื่องหมายของ journal ของคุณ{ $ws1 }{ $ws2 }เครื่องหมายของ journal: { $spoken }{ $ws1 }{ $ws1 }journal แสดงเครื่องหมายเดียวกันในหน้าเครือข่าย ควรตรงกันทุกประการ{ $ws1 }ตรงกับ journal ของคุณไหม? พิมพ์ { $literal3 } หรือ { $literal4 }:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = อีกขั้นเดียว: ตรวจเครื่องหมายของ journal ของคุณ{ $ws1 }{ $ws2 }เครื่องหมายของ journal ของคุณ: ตอนนี้ยังแสดงไม่ได้{ $ws1 }{ $ws1 }ตรวจสอบไม่ได้{ $ws1 }คอมพิวเตอร์นี้ระบุเครื่องหมายของ journal ของคุณไม่ได้ จึงไม่มีเครื่องหมายให้เทียบ พิมพ์ { $literal3 } เฉพาะเมื่อแน่ใจว่าลิงก์มาจาก journal ของคุณ{ $ws1 }พิมพ์ { $literal3 } เพื่อจับคู่ต่อแม้ยังไม่ได้ยืนยัน หรือ { $literal4 } เพื่อหยุด:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = ยกเลิกการจับคู่แล้ว ไม่มีข้อมูลที่คอมพิวเตอร์นี้เก็บไว้ถูกส่งไปยัง journal นั้นผ่านลิงก์นี้ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วตั้งค่าอีกครั้งเมื่อพร้อม

linux.pair.themarkwordsyougavedontmatchthejournalsma = คำที่คุณป้อนไม่ตรงกับเครื่องหมายของ journal คอมพิวเตอร์นี้จึงไม่ได้จับคู่ และไม่มีข้อมูลที่เก็บไว้ถูกส่งไปยัง journal นั้นผ่านลิงก์นี้ ตรวจคำ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณ แล้วตั้งค่าอีกครั้ง

linux.pair.thiscomputercouldntworkoutthejournalsmarks = คอมพิวเตอร์นี้ระบุเครื่องหมายของ journal ไม่ได้ จึงเทียบคำที่คุณป้อนไม่ได้ คอมพิวเตอร์นี้ยังไม่ได้จับคู่ และไม่มีข้อมูลที่เก็บไว้ถูกส่งไปยัง journal นั้นผ่านลิงก์นี้ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วตั้งค่าในเทอร์มินัลเพื่อตัดสินใจเอง

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = คอมพิวเตอร์นี้ระบุเครื่องหมายของ journal ไม่ได้ จึงเทียบคำที่คุณป้อนไม่ได้ กำลังรอให้คุณยืนยันเครื่องหมายของ journal ของคุณ สิ่งที่รอจะยังไม่เข้า journal ของคุณจนกว่าคุณจะยืนยัน เรียกใช้ { $literal1 } ในเทอร์มินัลเพื่อตัดสินใจเอง

linux.pair.whenyourereadyrunsolstonelinuxconfirm = เมื่อพร้อม ให้เรียกใช้: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = คุณระบุว่าเครื่องหมายนี้ไม่ตรงกับที่ journal ของคุณแสดง คอมพิวเตอร์นี้จึงไม่ได้จับคู่ และไม่มีข้อมูลที่เก็บไว้ถูกส่งไปยัง journal นั้นผ่านลิงก์นี้ คุณอาจวางลิงก์ผิดหรือมีบางอย่างผิดปกติ ขอรับลิงก์จับคู่ใหม่จาก journal ของคุณแล้วตั้งค่าอีกครั้ง หรือส่งอีเมลถึงเราที่ { $literal1 } เพื่อขอความช่วยเหลือ

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = ติดต่อเดสก์ท็อปเพื่อตรวจว่าต้องใช้อะไรไม่ได้

linux.panel.couldnotreachthesolstoneappx = ติดต่อแอป solstone ไม่ได้: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = ติดต่อเดสก์ท็อปนี้เพื่อตรวจว่าต้องใช้อะไรไม่ได้

linux.panel.donethepaneliconisinyourpanelnow = เสร็จแล้ว ตอนนี้ไอคอนอยู่ในแผงของคุณ

linux.panel.dontaskagain = ไม่ต้องถามอีก

linux.panel.erroractivityhelperassetsdirectorynotfound = ข้อผิดพลาด: ไม่พบไดเรกทอรีไฟล์ของตัวช่วยกิจกรรม

linux.panel.errorfailedtocopygnomeactivityhelperx = ข้อผิดพลาด: คัดลอกตัวช่วยกิจกรรมของ { $literal1 } ไม่สำเร็จ: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = ข้อผิดพลาด: คัดลอกตัวช่วยกิจกรรมของ { $literal1 } ไม่สำเร็จ: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = ข้อผิดพลาด: ไม่พบไฟล์ของตัวช่วยกิจกรรมใน { $source }

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 } ตอบกลับด้วยค่าที่ไม่รู้จัก: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 } ติดตั้งส่วนขยายแล้วแต่เปิดใช้ไม่ได้

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 } ถูกตั้งค่าไม่ให้โหลดส่วนขยาย จึงเรียกไอคอนบนแผงกลับมาด้วยวิธีนี้ไม่ได้

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = { $literal1 } ต้องใช้ส่วนขยาย 1 รายการเพื่อแสดงไอคอนบนแผง ใช้ไอคอนนั้นเพื่อพักและทำต่อ

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 } รับส่วนขยายแล้วแต่ไอคอนบนแผงยังไม่ปรากฏ เรียกใช้ { $literal2 } doctor เพื่อดูความคืบหน้า

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 } รับส่วนขยายแล้วแต่ไอคอนบนแผงยังไม่ปรากฏ รอสักครู่ จากนั้นเรียกใช้: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 } จะขอให้คุณยืนยัน ให้ตอบรับเพื่อเพิ่มส่วนขยายไอคอนบนแผง

linux.panel.gnomewouldnotturntheextensionon = { $literal1 } ไม่ยอมเปิดใช้ส่วนขยาย

linux.panel.installedactivityhelperassetstouserdatadirect = ติดตั้งไฟล์ของตัวช่วยกิจกรรมในไดเรกทอรีข้อมูลของผู้ใช้แล้ว

linux.panel.logoutandbackinthenrunthisagain = ลงชื่อออกแล้วเข้าใหม่ จากนั้นเรียกใช้คำสั่งนี้อีกครั้ง

linux.panel.nochangeyoucanrunthisagainanytime = ไม่มีการเปลี่ยนแปลง คุณเรียกใช้คำสั่งนี้อีกครั้งได้ทุกเมื่อ

linux.panel.noinstalledappindicatorextensiontoturnon = ไม่มีส่วนขยาย appindicator ที่ติดตั้งไว้ให้เปิดใช้

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = หมายเหตุ: คุณต้องเปิดใช้ส่วนขยายหรือสคริปต์ในเดสก์ท็อปเซสชันเอง

linux.panel.nothingherecansetupapanelicononthisdesktop = ไม่มีเครื่องมือที่ตั้งค่าไอคอนบนแผงของเดสก์ท็อปนี้ได้

linux.panel.nothingtodo = ไม่มีสิ่งที่ต้องทำ

linux.panel.nothingtosetuphere = ไม่มีสิ่งที่ต้องตั้งค่าที่นี่

linux.panel.notnow = ไว้ทีหลัง

linux.panel.notrunning = แอป solstone ไม่ได้ทำงานอยู่ จึงไม่มีงานให้พักหรือทำต่อ

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = พักอยู่ เรียกใช้ { $literal1 } resume เมื่อต้องการทำต่อ

linux.panel.setitup = ตั้งค่า

linux.panel.solstoneapp = แอป solstone

linux.panel.thedownloadedextensioncouldnotbeunpacked = แตกไฟล์ส่วนขยายที่ดาวน์โหลดมาไม่ได้

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = ดาวน์โหลดส่วนขยายไม่ได้ ตรวจสอบการเชื่อมต่อเครือข่าย

linux.panel.thegnomeextensionisalreadyonifthepanelicon = ส่วนขยาย { $literal1 } เปิดอยู่แล้ว หากยังไม่เห็นไอคอนบนแผง ให้ลงชื่อออกแล้วเข้าใหม่

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = ติดตั้งส่วนขยาย { $literal1 } แล้วแต่ยังปิดอยู่ กำลังเปิดใช้

linux.panel.thepaneliconextensionisinstalledbutgnomehas = ติดตั้งส่วนขยายไอคอนบนแผงแล้ว แต่ { $literal1 } ยังไม่โหลด

linux.panel.thepaneliconextensionisinstalledlogoutandba = ติดตั้งส่วนขยายไอคอนบนแผงแล้ว ลงชื่อออกแล้วเข้าใหม่ จากนั้นเรียกใช้ { $literal1 } อีกครั้ง

linux.panel.thepaneliconisalreadyavailableonthisdesktop = ไอคอนบนแผงพร้อมใช้งานบนเดสก์ท็อปนี้แล้ว

linux.panel.thepaneliconisnotsetupx = ยังไม่ได้ตั้งค่าไอคอนบนแผง: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = ไอคอนบนแผงพร้อมแล้ว คุณพักหรือทำต่อได้จากแผง

linux.panel.thesolstoneappisnotrunningsothereisnothing = แอป solstone ไม่ได้ทำงานอยู่ จึงไม่มีงานให้พักหรือทำต่อ

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = เดสก์ท็อปนี้ไม่อนุญาตให้ติดตั้งส่วนขยาย

linux.panelicon.resumed = ทำต่อแล้ว

linux.screenshots.bringcount = { $count ->
       *[other] นำเข้าภาพหน้าจอ { $formatted } ภาพ
    }

linux.screenshots.refusedcount = { $count ->
       *[other] นำเข้าภาพหน้าจอ { $formatted } ภาพไม่ได้ จึงยังอยู่ในโฟลเดอร์
    }

linux.screenshots.total = { $count ->
       *[other] ภาพหน้าจอ { $formatted } ภาพ
    }

linux.screenshots.unreadablecount = { $count ->
       *[other] อ่านภาพหน้าจอ { $formatted } ภาพไม่ได้
    }

linux.service.currentexecutablehasnoparentdirectory = ไฟล์ที่เรียกใช้อยู่ไม่มีไดเรกทอรีแม่

linux.service.errorremovingxx = นำ { $value1 } ออกไม่ได้: { $error }

linux.service.errorwritingservicefilesx = เขียนไฟล์บริการไม่ได้: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = ยังไม่ได้ตั้งค่า HOME จึงหาไฟล์บริการของผู้ใช้ไม่ได้

linux.service.invalidservicepid = PID ของบริการไม่ถูกต้อง

linux.service.removed = นำ { $value1 } ออกแล้ว

linux.service.servicepidunavailable = ไม่มี PID ของบริการ

linux.service.servicerestartfailedx = เริ่มบริการใหม่ไม่สำเร็จ: { $error }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = systemctl เริ่ม { $literal1 }.service ใหม่ไม่ได้:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = ไม่พบ systemctl

linux.service.systemctlstopfailed = systemctl stop ไม่สำเร็จ

linux.service.warningcouldnotremoveerror = คำเตือน: นำ { $value1 } ออกไม่ได้: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = คำเตือน: นำการลงทะเบียนเบราว์เซอร์ออกไม่ครบ: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = คำเตือน: เขียนการลงทะเบียนเบราว์เซอร์ไม่ครบ: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = คำเตือน: systemctl enable --now ไม่สำเร็จ เรียกใช้ "{ $literal1 }" เพื่อตรวจข้อผิดพลาด

linux.service.warningsystemctlenablenowfailedxrunsystemctl = คำเตือน: systemctl enable --now ไม่สำเร็จ: { $error } เรียกใช้ "{ $literal1 }" เมื่อ systemd พร้อมใช้งาน

linux.service.warningsystemctlstartfailedrunsystemctluserst = คำเตือน: systemctl start ไม่สำเร็จ เรียกใช้ "{ $literal1 }" เพื่อตรวจข้อผิดพลาด

linux.service.warningsystemctlstartfailedxrunsystemctluser = คำเตือน: systemctl start ไม่สำเร็จ: { $error } เรียกใช้ "{ $literal1 }" เมื่อ systemd พร้อมใช้งาน

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = คำเตือน: systemctl { $operation } ไม่สำเร็จ เรียกใช้ "{ $literal1 } { $operation }" เพื่อตรวจข้อผิดพลาด

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = คำเตือน: systemctl { $operation } ไม่สำเร็จ: { $error } เรียกใช้ "{ $literal1 } { $operation }" เมื่อ systemd พร้อมใช้งาน

linux.service.wrotex = เขียน { $value1 } แล้ว

linux.shared.cli.versionlastknown = { $value1 } (ข้อมูลล่าสุดที่ทราบ)

linux.shared.copy.connected = เชื่อมต่อแล้ว

linux.shared.copy.status = สถานะ

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = journal ของคุณแสดงเครื่องหมายเดียวกันในหน้าเครือข่าย ต้องตรงกันทุกประการ

linux.shared.health.unknown = ไม่ทราบ

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = confirm ถามคุณเรื่องเครื่องหมายของ journal ที่นี่ไม่ได้ เรียกใช้ในเทอร์มินัล หรือระบุคำทั้งสองในเครื่องหมายด้วย --mark "word word"

linux.shared.pair.couldntverify = ตรวจสอบไม่ได้

linux.shared.pair.doesthismatchyourjournaltypeyesorno = ตรงกับ journal ของคุณไหม? พิมพ์ { $literal1 } หรือ { $literal2 }:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = ระบุคำทั้งสองในเครื่องหมายของ journal ของคุณ เช่น { $literal1 }

linux.shared.pair.notpaired = ยังไม่ได้จับคู่

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = setup ถามคุณเรื่องเครื่องหมายของ journal ที่นี่ไม่ได้ เรียกใช้ในเทอร์มินัล หรือระบุคำทั้งสองในเครื่องหมายด้วย --mark "word word"

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = คำทั้งสองในเครื่องหมายที่หน้าเครือข่ายใน journal ของคุณแสดง ต้องระบุเมื่อไม่มีเทอร์มินัลให้ถาม

linux.shared.pair.typecontinuetopairanywayorcanceltostop = พิมพ์ { $literal1 } เพื่อจับคู่ต่อแม้ยังไม่ได้ยืนยัน หรือ { $literal2 } เพื่อหยุด:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = กำลังรอให้คุณยืนยันเครื่องหมายของ journal ของคุณ สิ่งที่รอจะยังไม่เข้า journal ของคุณจนกว่าคุณจะยืนยัน

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = ยืนยันเครื่องหมายของ journal ของคุณแล้ว ไม่ต้องดำเนินการ

linux.shared.tray.offline = ออฟไลน์

linux.sharedsources.also = มีบนอุปกรณ์อื่นด้วย

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = จากอุปกรณ์อื่น { $count } เครื่อง

linux.sharedsources.one = จากอุปกรณ์อีกเครื่อง

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = กิจกรรมบนหน้าจอยังเปิดอยู่

linux.shell.afternoon = สวัสดีตอนบ่าย

linux.shell.amountsince = { $total } ตั้งแต่ { $date }

linux.shell.attention = ต้องตรวจสอบ

linux.shell.browserunavailable = เริ่มรับหน้าเว็บจากเบราว์เซอร์ไม่ได้ในตอนนี้

linux.shell.checking = กำลังตรวจสอบ…

linux.shell.evening = สวัสดีตอนเย็น

linux.shell.hourcount = { $count ->
       *[other] { $display } ชั่วโมง
    }

linux.shell.hoursago = { $count ->
       *[other] { $display } ชั่วโมงที่แล้ว
    }

linux.shell.intakeunreadable = อ่านบันทึกปริมาณข้อมูลที่รับเข้าไม่ได้

linux.shell.itemcount = { $count ->
       *[other] { $display } รายการ
    }

linux.shell.lessthanminute = ไม่ถึง 1 นาที

linux.shell.lessthanminuteleft = พักอยู่ เหลือไม่ถึง 1 นาที

linux.shell.minutecount = { $count ->
       *[other] { $display } นาที
    }

linux.shell.minutesago = { $minutes } นาทีที่แล้ว

linux.shell.month.april = เมษายน

linux.shell.month.august = สิงหาคม

linux.shell.month.december = ธันวาคม

linux.shell.month.february = กุมภาพันธ์

linux.shell.month.january = มกราคม

linux.shell.month.july = กรกฎาคม

linux.shell.month.june = มิถุนายน

linux.shell.month.march = มีนาคม

linux.shell.month.may = พฤษภาคม

linux.shell.month.november = พฤศจิกายน

linux.shell.month.october = ตุลาคม

linux.shell.month.september = กันยายน

linux.shell.monthday = { $day } { $month }

linux.shell.monthdayyear = { $day } { $month } { $year }

linux.shell.morning = สวัสดีตอนเช้า

linux.shell.notecount = { $count ->
       *[other] โน้ต { $display } รายการ
    }

linux.shell.pagecount = { $count ->
       *[other] หน้าเว็บ { $display } หน้า
    }

linux.shell.readytosetup = พร้อมตั้งค่า

linux.shell.screenmissingplugin = ขาดปลั๊กอิน { $literal1 }

linux.shell.screensharingnotallowed = ไม่ได้รับอนุญาตให้แชร์หน้าจอ

linux.shell.screenshotcount = { $count ->
       *[other] ภาพหน้าจอ { $display } ภาพ
    }

linux.shell.screenstartfailed = เริ่มรับข้อมูลหน้าจอไม่สำเร็จ

linux.shell.settingup = กำลังตั้งค่า

linux.shell.terminalunavailable = เริ่มรับเซสชันเทอร์มินัลไม่ได้ในตอนนี้

linux.shell.tileneedsattention = { $source } ต้องตรวจสอบ

linux.shell.untilresume = พักอยู่จนกว่าคุณจะทำต่อ

linux.shell.withaudio = พร้อมเสียง

linux.shell.withaudioactivity = พร้อมเสียงและกิจกรรม

linux.shell.yesterday = เมื่อวาน

linux.state.stoppedbyanerrorrestarting = หยุดเพราะข้อผิดพลาด กำลังเริ่มใหม่

linux.state.terminalisoff = การรับข้อมูลจากเทอร์มินัลปิดอยู่

linux.state.tmuxnotfound = ไม่พบ { $literal1 }

linux.state.waitingsolstonefortmuxisstillinstalled = กำลังรอ: ยังติดตั้ง solstone สำหรับ { $literal1 } อยู่ เปิดการรับข้อมูลจากเทอร์มินัลในแอป หรือเรียกใช้ `{ $literal2 } terminal on` เพื่อย้ายเข้ามา

linux.status.browsernobrowserconnected = เบราว์เซอร์: ยังไม่มีเบราว์เซอร์เชื่อมต่อ

linux.status.browserthesolstoneappisnotrunning = เบราว์เซอร์: แอป solstone ไม่ได้ทำงานอยู่

linux.status.pausedsononewpagesaretaken = { $ws1 }พักอยู่ จึงไม่รับหน้าเว็บใหม่

linux.status.theroomforbrowserpagesonthis = { $ws1 }พื้นที่เก็บหน้าเว็บบนคอมพิวเตอร์นี้เต็ม จึงไม่รับหน้าเว็บใหม่จนกว่าบางหน้าจะเข้า journal ของคุณ

linux.sync.checkingjournal = กำลังตรวจสอบ journal…

linux.sync.checkingx = กำลังตรวจสอบ { $day }…

linux.sync.probefailednextinxs = { $count ->
       *[other] ทดสอบการเชื่อมต่อไม่สำเร็จ จะทดสอบอีกครั้งใน { $count } วินาที
    }

linux.sync.probingjournal = กำลังทดสอบการเชื่อมต่อ journal…

linux.sync.syncing = กำลังซิงก์…

linux.sync.uploadingx = กำลังอัปโหลด { $segment-key }

linux.sync.xsuntilprobe = { $count ->
       *[other] อีก { $count } วินาทีจะทดสอบการเชื่อมต่อ
    }

linux.synchealth.ifyourecentlyresetjournal = หากเพิ่งรีเซ็ต journal ของคุณ ให้จับคู่อุปกรณ์นี้อีกครั้ง

linux.synchealth.thisislesscertainthan = กรณีนี้ยืนยันได้ไม่แน่ชัดเท่าการเชื่อมต่อโดยตรง

linux.terminal.control.bringold = กำลังย้ายสิ่งที่รออยู่

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation } แอป solstone ไม่ได้ทำงานอยู่ การเปลี่ยนแปลงนี้จะมีผลเมื่อแอปเริ่ม

linux.terminal.control.couldnotmovesolstonetmux = ย้าย solstone สำหรับ { $literal1 } เข้ามาไม่ได้: { $error }

linux.terminal.control.couldnotreachsolstoneapp = ติดต่อแอป solstone ไม่ได้: { $error }

linux.terminal.control.couldnotrecordmoveyet = ยังบันทึกการย้ายไม่ได้: { $error }

linux.terminal.control.couldnotsavethaterror = บันทึกไม่ได้: { $error }

linux.terminal.control.ignoredsettingkey = { $ws1 }ข้ามการตั้งค่า: { $key }

linux.terminal.control.isoff = การรับข้อมูลจากเทอร์มินัลปิดอยู่

linux.terminal.control.ison = การรับข้อมูลจากเทอร์มินัลเปิดอยู่

linux.terminal.control.morethanoneoldpairing = { $ws1 }มีการจับคู่เดิมมากกว่า 1 รายการ: { $value1 }

linux.terminal.control.moving = กำลังย้าย solstone สำหรับ tmux เข้ามา

linux.terminal.control.movingsolstonetmuxneedsok = ต้องได้รับการยืนยันจากคุณก่อนย้าย solstone สำหรับ { $literal1 } เรียกใช้ในเทอร์มินัล หรือเพิ่ม --yes ใน `terminal adopt-{ $literal1 }`

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }กำลังย้าย solstone สำหรับ { $literal2 } เข้ามา: { $phase }

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }จะรับประวัติเทอร์มินัลใหม่จากนี้ และสิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่ ({ $reason })

linux.terminal.control.nosolstonetmuxmove = ไม่มี solstone สำหรับ { $literal1 } ให้ย้ายเข้ามา

linux.terminal.control.problem = { $ws1 }ปัญหา: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = อ่านบันทึกการย้าย solstone สำหรับ { $literal1 } ไม่ได้: { $value1 } ติดต่อฝ่ายช่วยเหลือและอย่าลบบันทึกนี้

linux.terminal.control.screenaudiorestartappafter = หน้าจอและเสียง: เริ่มแอปใหม่หลังลงชื่อเข้าใช้เดสก์ท็อปที่เครื่องนี้

linux.terminal.control.screenisoff = การรับหน้าจอ เสียง และกิจกรรมบนเดสก์ท็อปปิดอยู่

linux.terminal.control.screenison = การรับหน้าจอ เสียง และกิจกรรมบนเดสก์ท็อปเปิดอยู่

linux.terminal.control.screenoffstatus = หน้าจอ เสียง และกิจกรรมบนเดสก์ท็อป: ปิด

linux.terminal.control.solstoneappdidnotanswer = แอป solstone ตอบไม่ทันเวลา รอสักครู่แล้วลองอีกครั้ง

linux.terminal.control.solstoneappdidnotanswer2 = แอป solstone ไม่ตอบ จึงไม่มีอะไรเปลี่ยนแปลง รอสักครู่แล้วลองอีกครั้ง

linux.terminal.control.solstoneappisstartingtry = แอป solstone กำลังเริ่มทำงาน รอสักครู่แล้วลองอีกครั้ง

linux.terminal.control.solstoneappisstillmoving = แอป solstone ยังย้าย solstone สำหรับ { $literal1 } อยู่ ระบบจะทำต่อจนเสร็จเอง

linux.terminal.control.solstoneappneedsrestartingbefore = ต้องเริ่มแอป solstone ใหม่ก่อนจึงจะย้าย solstone สำหรับ { $literal1 } เข้ามาได้

linux.terminal.control.solstonetmuxhasalreadymoved = ย้าย solstone สำหรับ { $literal1 } เข้ามาแล้ว

linux.terminal.control.solstonetmuxhasmoved = ย้าย solstone สำหรับ { $literal1 } เข้ามาแล้ว

linux.terminal.control.solstonetmuxhasmovedsolstone = ย้าย solstone สำหรับ { $literal1 } เข้ามาแล้ว แอป solstone จะทำส่วนที่เหลือให้เสร็จเมื่อเริ่มทำงาน

linux.terminal.control.solstonetmuxisstillinstalled = ยังติดตั้ง solstone สำหรับ { $literal1 } อยู่บนคอมพิวเตอร์นี้ การรับข้อมูลจากเทอร์มินัลจึงยังปิดอยู่

linux.terminal.control.stopold = กำลังหยุดแอปเดิม

linux.terminal.control.thismovessolstonetmuxinto = การดำเนินการนี้จะย้าย solstone สำหรับ { $literal1 } เข้ามาในแอปนี้และหยุดแอปเดิมถาวร สิ่งที่ยังรอจะเข้า journal ของคุณผ่านแอปนี้ สิ่งที่ส่งไม่ได้จะอยู่บนคอมพิวเตอร์นี้ หากแอปนี้ยังไม่ได้จับคู่ แอปจะจับคู่กับ journal ที่ solstone สำหรับ { $literal1 } ใช้อยู่ ย้ายตอนนี้ไหม? [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.waitinganswer = { $ws1 }กำลังรอ: { $answer }

linux.terminal.malformedcommand = คำสั่งมีรูปแบบไม่ถูกต้อง

linux.terminal.state.stoppedbyerrorrestartingerror = หยุดเพราะข้อผิดพลาด กำลังเริ่มใหม่: { $error }

linux.terminal.takeover.couldnotremoveerror = นำ { $value1 } ออกไม่ได้: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 } ไม่ใช่บริการ solstone สำหรับ { $literal1 } จึงไม่มีอะไรเปลี่ยนแปลง

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = บันทึกการตั้งค่าเทอร์มินัลไม่ได้: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = เปิดการรับข้อมูลจากเทอร์มินัลไม่ได้: { $error }

linux.terminal.warning = คำเตือน: { $detail }

linux.tray.aboutsolstone = เกี่ยวกับ solstone

linux.tray.cachexmb = แคช: { $value1 } MB

linux.tray.cantcheckwhichsessionisinfront = ตรวจไม่ได้ว่าเซสชันใดอยู่หน้าจอ

linux.tray.cantreachyourdesktop = ติดต่อเดสก์ท็อปของคุณไม่ได้

linux.tray.connectedallcaughtup = เชื่อมต่อแล้ว · ซิงก์ครบแล้ว

linux.tray.idlescreeninactive = ไม่ได้ใช้งาน (หน้าจอไม่ทำงาน)

linux.tray.n15minutes = 15 นาที

linux.tray.n1hour = 1 ชม.

linux.tray.n30minutes = 30 นาที

linux.tray.notpaired = ยังไม่ได้จับคู่

linux.tray.notrunning = ไม่ได้ทำงาน

linux.tray.openjournal = เปิด journal

linux.tray.opensettings = เปิดการตั้งค่า

linux.tray.pausedxmremaining = { $count ->
       *[other] พักอยู่ (เหลือ { $count } นาที)
    }

linux.tray.quitsolstone = ออกจาก solstone

linux.tray.resume = ทำต่อ

linux.tray.resumexmremaining = { $count ->
       *[other] ทำต่อ (เหลือ { $count } นาที)
    }

linux.tray.screenintakecantstart = เริ่มรับข้อมูลหน้าจอไม่ได้

linux.tray.screenintakecouldntstart = เริ่มรับข้อมูลหน้าจอไม่สำเร็จ

linux.tray.screenneedsattention = หน้าจอต้องตรวจสอบ

linux.tray.screensharingnotallowed = ไม่ได้รับอนุญาตให้แชร์หน้าจอ

linux.tray.tooltip = { $status }{ $break }{ $health }

linux.tray.untiliresume = จนกว่าฉันจะทำต่อ

linux.tray.waitingforscreenintake = กำลังรอรับข้อมูลหน้าจอ

linux.tray.waitingforyourdesktop = กำลังรอเดสก์ท็อปของคุณ

linux.tray.waitingnoneofyoursessionsisinfront = กำลังรอ (ไม่มีเซสชันของคุณอยู่หน้าจอ)

linux.tray.waitingyoursessionisntinfront = กำลังรอ (เซสชันของคุณไม่ได้อยู่หน้าจอ)

linux.ui.terminalterminalstatus = เทอร์มินัล: { $terminal-status }

linux.window.addmore = เพิ่มอีก

linux.window.allcaughtup = ซิงก์ครบแล้ว

linux.window.brightharbor = สว่าง · ท่าเรือ

linux.window.browsers = เบราว์เซอร์

linux.window.browsersbreath = บนเว็บไซต์ที่คุณอนุญาต ส่วนขยาย solstone จะรับข้อความและเค้าโครงคร่าว ๆ ของหน้าเว็บ แล้วทั้งหมดจะเข้าสู่ journal ของคุณ

linux.window.browsersgap = หน้าเว็บมาจากส่วนขยาย solstone ไม่มีสวิตช์สำหรับส่วนขยายที่นี่

linux.window.cancel = ยกเลิก

linux.window.checkingyourjournal = กำลังตรวจสอบ journal ของคุณ

linux.window.choosefiles = เลือกไฟล์…

linux.window.choosenewdownloadname = เลือกชื่อใหม่เพื่อเก็บไฟล์เดิมไว้

linux.window.close = ปิด

linux.window.connectajournal = เชื่อมต่อกับ journal

linux.window.connected = เชื่อมต่อแล้ว

linux.window.connection = การเชื่อมต่อ

linux.window.everythinginyourjournal = ทุกอย่างอยู่ใน journal ของคุณ

linux.window.files = ไฟล์

linux.window.foregroundtitleurlidle = { $route }; แอปด้านหน้า { $foreground }; ชื่อหน้าต่าง { $title }; url { $url }; ไม่ได้ใช้งาน { $idle }

linux.window.goesalongwithit = มาพร้อมกัน

linux.window.help = ความช่วยเหลือ

linux.window.home = ‹ หน้าหลัก

linux.window.home.vcb176487 = หน้าหลัก

linux.window.import = นำเข้า

linux.window.keptonthiscomputer = เก็บไว้บนคอมพิวเตอร์นี้

linux.window.kilobytes = { $size } KB

linux.window.lastreached = เชื่อมต่อได้ล่าสุด

linux.window.lasttakenin = รับข้อมูลล่าสุด

linux.window.leftout = เว้นไว้แล้ว

linux.window.megabytes = { $size } MB

linux.window.nothingyet = ยังไม่มี

linux.window.notpaired = ยังไม่ได้จับคู่

linux.window.obsidian = { $literal1 }

linux.window.offsub = คุณเปิดใช้ได้ทุกเมื่อ

linux.window.ok = ตกลง

linux.window.onthisdevice = บนอุปกรณ์นี้

linux.window.pause = พัก ▾

linux.window.recent = ล่าสุด

linux.window.remove = นำออก

linux.window.remove.vf022f0fa = นำ { $value1 } ออกไหม?

linux.window.resume = ทำต่อ

linux.window.screen = หน้าจอ

linux.window.screenaudioandactivitystillon = การรับเสียงและกิจกรรมยังเปิดอยู่

linux.window.screenaudiostillon = การรับเสียงยังเปิดอยู่

linux.window.screenbreath = แอป solstone รับสิ่งที่อยู่บนหน้าจอสำหรับ journal ของคุณ กิจกรรมบนเดสก์ท็อปจะเริ่มพร้อมหน้าจอ เว้นแต่คุณจะปิดไว้ด้านล่าง

linux.window.screenloginunavailable = ตรวจไม่ได้ว่าเซสชันใดอยู่หน้าจอ

linux.window.screenmissingelements = เริ่มรับข้อมูลหน้าจอไม่ได้: { $literal1 } ไม่มี { $elements } ติดตั้งปลั๊กอิน { $literal2 }, good และ base ของ { $literal1 } ผ่านตัวจัดการแพ็กเกจ แล้วเลือก "ลองอีกครั้ง"

linux.window.screenmissingelementsx11 = เริ่มรับข้อมูลหน้าจอไม่ได้: { $literal1 } ไม่มี { $elements } ติดตั้งปลั๊กอิน good และ base ของ { $literal1 } ผ่านตัวจัดการแพ็กเกจ แล้วเลือก "ลองอีกครั้ง"

linux.window.screenretrying = การรับข้อมูลหน้าจอไม่เริ่มในการลองครั้งแรก จะลองอีกครั้งในอีกสักครู่

linux.window.screensharingnotallowed = ไม่อนุญาตให้แชร์หน้าจอ เลือก "ลองอีกครั้ง" เพื่อแชร์หน้าจอ หรือปิดหน้าจอเพื่อหยุดกิจกรรมบนเดสก์ท็อป

linux.window.screensound = เสียงรวมทั้งเสียงจากไมโครโฟนและเสียงที่คอมพิวเตอร์นี้เล่น หากไม่มีอย่างใดอย่างหนึ่ง อีกอย่างยังเข้ามาได้

linux.window.screenstartfailed = เริ่มรับข้อมูลหน้าจอไม่สำเร็จ

linux.window.screenunreachable = ติดต่อเดสก์ท็อปของคุณไม่ได้

linux.window.screenwaiting = กำลังรอรับข้อมูลหน้าจอ

linux.window.sidebar = แถบด้านข้าง

linux.window.sofar = จนถึงตอนนี้

linux.window.somethingyouwereaddingdidntfinish = เก็บบางรายการที่คุณกำลังเพิ่มไม่เสร็จ เพิ่มอีกครั้ง

linux.window.sources = แหล่งข้อมูล

linux.window.status = สถานะ

linux.window.status.vaff1290e = ‹ สถานะ

linux.window.technicaldetails = รายละเอียดทางเทคนิค

linux.window.terminal = เทอร์มินัล


linux.window.thecopyisalreadygonesothis = สำเนาไม่มีอยู่แล้ว การดำเนินการนี้เพียงนำรายการออกจากที่นี่

linux.window.thiscomputer = คอมพิวเตอร์เครื่องนี้

linux.window.thisremovesthecopyonthisdevice = การดำเนินการนี้จะนำสำเนาบนอุปกรณ์นี้ออก journal ของคุณอาจยังนำเข้าสำเนาที่มีอยู่แล้ว

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = การดำเนินการนี้จะนำสำเนาบนอุปกรณ์นี้ออก รายการจึงจะส่งไม่ถึง journal ของคุณ

linux.window.trying = กำลังลอง…

linux.window.trynow = ลองตอนนี้

linux.window.updates = การอัปเดต

linux.window.yourjournal = journal ของคุณ

linux.window.yourjournal.vc43fd4d5 = journal · ของคุณ

linux.home.tile.a11y.hint = เปิดไทล์นี้
linux.home.tile.a11y.kind = ไทล์
linux.home.tile.a11y.moved = ย้ายไปลำดับที่ { $position } จาก { $count }
linux.home.tile.menu.earlier = เลื่อนไปก่อนหน้า
linux.home.tile.menu.later = เลื่อนไปถัดไป
linux.home.tile.menu.unpin = นำออกจากหน้าหลัก
linux.home.tile.offline = เปิดเมื่อเชื่อมต่อแล้ว
linux.home.tile.origin.agent = สร้างโดย { $agent }
linux.home.tile.origin.file = เพิ่มจากไฟล์
linux.home.tile.origin.record = จาก @{ $handle }
linux.home.tile.origin.record.nohandle = ไทล์สาธารณะ

linux.folders.photos.chooseinjournal = เลือกสิ่งที่จะนำเข้า

linux.folders.photos.chooseolderinjournal = เลือกรูปภาพเก่าใน journal ของคุณ

linux.folders.photos.exportgeneric = โฟลเดอร์นี้ดูเหมือนไฟล์ส่งออกรูปภาพ เปิด journal ของคุณเพื่อดูรายละเอียด

linux.folders.photos.exporttakeout = โฟลเดอร์นี้ดูเหมือนไฟล์ส่งออกจาก Google Takeout เปิด journal ของคุณเพื่อดูรายละเอียด

linux.folders.photos.futureonlynote = มีผลกับรูปภาพใหม่ที่เพิ่มต่อจากนี้ รูปภาพเก่าจะคงเดิม ยกเว้นคุณจะสแกนเพื่อเลือกใน journal ของคุณ

linux.folders.photos.heading = รูปภาพในโฟลเดอร์นี้

linux.folders.photos.interpretation = ชนิดของโฟลเดอร์นี้

linux.folders.photos.interpretationnote = คอลเลกชันรูปภาพส่วนตัวให้ journal ของคุณเลือกจากรูปภาพที่มีวันที่ในโฟลเดอร์นี้ ส่วนโฟลเดอร์รวมหลายประเภทจะเว้นรูปภาพไว้ ยกเว้นรูปที่มีวันที่พร้อมคะแนนบวก คำบรรยาย หรือคำสำคัญ หรือที่คุณรวมไว้ใน journal

linux.folders.photos.keeporiginals = เก็บไฟล์รูปภาพต้นฉบับ

linux.folders.photos.keeporiginalsnote = โดยค่าเริ่มต้นจะนำเข้าสำเนาขนาดเล็กของรูปภาพที่เลือก หากเปิดใช้จะเก็บไฟล์ต้นฉบับ (ไม่เกิน 64 MB ในรูปแบบที่รองรับ) สำหรับรูปภาพที่เลือกใหม่ต่อจากนี้ รูปภาพที่อยู่ใน journal ของคุณแล้วจะคงเดิม

linux.folders.photos.mixed = โฟลเดอร์รวมหลายประเภท

linux.folders.photos.openjournal = เปิดใน journal ของคุณ

linux.folders.photos.personal = คอลเลกชันรูปภาพส่วนตัว

linux.folders.photos.scanolder = สแกนรูปภาพเก่า

linux.folders.photos.setupintro = แอป solstone สแกนรายละเอียดรูปภาพก่อนเพื่อให้ journal ของคุณนับจำนวนที่มีอยู่ รูปภาพใหม่ที่ตรงเงื่อนไขจะเข้ามาต่อจากนี้ ส่วนรูปภาพเก่าจะคงเดิมจนกว่าคุณจะเลือกช่วงเวลาย้อนหลังใน journal

linux.folders.photos.spanactivityonly = ช่วงเวลานี้ครอบคลุมรายการอื่นทั้งหมดในโฟลเดอร์นี้ รูปภาพเก่าจะคงเดิม

linux.folders.photos.status =
    { $count ->
       *[other] รูปภาพที่เลือก { $inJournal } จาก { $selected } รูปอยู่ใน journal ของคุณ
    }

linux.folders.photos.statuschoose = สแกนเสร็จแล้ว เปิด journal ของคุณเพื่อดูจำนวนและเลือกสิ่งที่จะนำเข้า

linux.folders.photos.statusinjournal =
    { $count ->
       *[other] รูปภาพ { $display } รูปอยู่ใน journal ของคุณ
    }

linux.folders.photos.statusnewonlyolder = กำลังรอรูปภาพใหม่ เปิด journal ของคุณเพื่อดูจำนวนและเลือกรูปภาพเก่า

linux.folders.photos.statusnone = ยังไม่มีรูปภาพที่เลือก

linux.folders.photos.statusolderscanned = สแกนรูปภาพเก่าแล้ว เปิด journal ของคุณเพื่อดูจำนวนและเลือกช่วงเวลาย้อนหลัง

linux.folders.photos.statusoriginals =
    { $count ->
       *[other] ไฟล์ต้นฉบับที่เลือก { $display } ไฟล์
    }

linux.folders.photos.statuspaused = พักการเลือกรูปภาพอยู่ ไม่มีรูปภาพเข้ามา

linux.folders.photos.statusscanning = กำลังสแกนรายละเอียดรูปภาพ… ไม่มีรูปภาพเข้ามาระหว่างสแกน

linux.folders.photos.statusscanpaused = พักการสแกนรูปภาพอยู่ ทำต่อเพื่อสแกนรายละเอียดให้เสร็จ

linux.folders.photos.statusundated =
    { $count ->
       *[other] รูปภาพ { $display } รูปไม่มีวันที่ถ่าย ตรวจทานใน journal ของคุณ
    }

linux.folders.photos.statuswaitingnew = กำลังรอรูปภาพใหม่

linux.folders.photos.unavailablecount =
    { $count ->
       *[other] รูปภาพ { $display } รูปใช้งานไม่ได้
    }

linux.folders.photos.useselection = เลือกรูปภาพด้วย journal ของคุณ

linux.folders.photos.useselectionoff = รูปภาพที่มีอยู่แล้วจะคงเดิม การเปิดใช้จะมีผลกับรูปภาพใหม่ที่เพิ่มต่อจากนี้เท่านั้น

linux.folders.photos.useselectionon = แอป solstone อ่านรายละเอียดรูปภาพเพื่อให้ journal ของคุณเลือกได้ว่าจะนำเข้ารูปไหนก่อนที่แอปจะอ่านไฟล์ฉบับเต็ม

linux.folders.photos.waitingdevice =
    { $count ->
       *[other] รูปภาพ { $display } รูปรออยู่บนคอมพิวเตอร์เครื่องนี้
    }

linux.import.discovery.a11ydismiss = ปิด { $name }

linux.import.discovery.a11yimport = นำเข้า { $name }

linux.import.discovery.a11yrecover = แสดง { $name } อีกครั้ง

linux.import.discovery.a11yreveal = แสดง { $name } ในไฟล์

linux.import.discovery.actioncancel = ยกเลิก

linux.import.discovery.actioncheckagain = ตรวจสอบอีกครั้ง

linux.import.discovery.actioncheckanother = ตรวจสอบโฟลเดอร์อื่น…

linux.import.discovery.actioncheckdefault = ตรวจสอบ { $folder }

linux.import.discovery.actionchecknow = ตรวจสอบตอนนี้

linux.import.discovery.actionchooseanother = เลือกโฟลเดอร์อื่น…

linux.import.discovery.actionchoosefolder = เลือกโฟลเดอร์…

linux.import.discovery.actionchooselocal = เลือกโฟลเดอร์ในเครื่อง…

linux.import.discovery.actionclose = ปิดผลลัพธ์

linux.import.discovery.actiondismiss = ปิด

linux.import.discovery.actionimport = นำเข้า…

linux.import.discovery.actionreveal = แสดงในไฟล์

linux.import.discovery.actionshowagain = แสดงอีกครั้ง

linux.import.discovery.actionswitchrepeat = เปลี่ยนการตรวจสอบซ้ำไปที่ { $folder }

linux.import.discovery.actiontryagain = ลองอีกครั้ง

linux.import.discovery.actionturnoff = ปิด

linux.import.discovery.alldismissed = ปิดคำแนะนำทั้งหมดจากการตรวจสอบนี้แล้ว

linux.import.discovery.cancelled = ยกเลิกการตรวจสอบแล้ว

linux.import.discovery.checkedheader = ตรวจสอบ { $folder } แล้ว · { $when }

linux.import.discovery.checkingdetail = กำลังอ่านชื่อไฟล์และรายชื่อไฟล์ใน ZIP ในเครื่อง

linux.import.discovery.checkingfolder = กำลังตรวจสอบ { $folder }…

linux.import.discovery.confirmbtnentire = นำเข้าทั้งไฟล์

linux.import.discovery.confirmbtnfile = นำเข้าไฟล์

linux.import.discovery.confirmbtnleave = ปล่อยไว้ที่นี่

linux.import.discovery.confirmdestination = ปลายทาง

linux.import.discovery.confirmhealthsized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะเก็บไว้หนึ่งชั่วโมงเพื่อให้คุณดูตัวอย่างและยืนยันก่อนเพิ่มสิ่งใด และจะลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อกระบวนการสิ้นสุด

linux.import.discovery.confirmhealthunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะเก็บไว้หนึ่งชั่วโมงเพื่อให้คุณดูตัวอย่างและยืนยันก่อนเพิ่มสิ่งใด และจะลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อกระบวนการสิ้นสุด

linux.import.discovery.confirmmixedbloggersized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Blogger ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

linux.import.discovery.confirmmixedbloggerunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Blogger ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

linux.import.discovery.confirmmixedgeminisized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะกิจกรรม Gemini ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับสำหรับ Gemini ใน journal ของคุณ

linux.import.discovery.confirmmixedgeminiunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะกิจกรรม Gemini ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับสำหรับ Gemini ใน journal ของคุณ

linux.import.discovery.confirmmixedkeepbloggersized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Google Keep และ Blogger ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

linux.import.discovery.confirmmixedkeepbloggerunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Google Keep และ Blogger ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

linux.import.discovery.confirmmixedkeepsized = ไฟล์ขนาด { $size } ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Google Keep ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

linux.import.discovery.confirmmixedkeepunsized = ไฟล์ทั้งหมดจะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า แม้ว่าการนำเข้านี้จะนำเข้าเฉพาะ Google Keep ก็ตาม journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

linux.import.discovery.confirmregularautoremovesized = ไฟล์ขนาด { $size } นี้จะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

linux.import.discovery.confirmregularautoremoveunsized = ไฟล์นี้จะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ

linux.import.discovery.confirmregularkeepablesized = ไฟล์ขนาด { $size } นี้จะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับสำหรับรูปแบบนี้ใน journal ของคุณ

linux.import.discovery.confirmregularkeepableunsized = ไฟล์นี้จะส่งไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า journal ของคุณจะตรวจสอบและลบสำเนาที่อัปโหลดโดยอัตโนมัติเมื่อนำเข้าเสร็จ เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับสำหรับรูปแบบนี้ใน journal ของคุณ

linux.import.discovery.defermark = ยืนยันเครื่องหมายของ journal ของคุณก่อนตรวจสอบหาไฟล์ส่งออก คุณยังเลือกไฟล์ด้วยตนเองได้

linux.import.discovery.deferoffline = ไม่สามารถติดต่อ journal ของคุณได้ในขณะนี้ แอปนี้จึงยืนยันไม่ได้ว่ารองรับรูปแบบไฟล์ส่งออกใดบ้าง เลือกไฟล์ด้วยตนเอง หรือลองอีกครั้งเมื่อเชื่อมต่อแล้ว

linux.import.discovery.deferunpaired = เชื่อมต่อ journal เพื่อค้นหาไฟล์ส่งออกที่นี่ journal ของคุณจะบอกแอปนี้ว่ารองรับรูปแบบใดบ้าง คุณยังเลือกไฟล์ด้วยตนเองได้

linux.import.discovery.deferunsupported = อัปเดต journal ของคุณเพื่อค้นหาไฟล์ส่งออกที่รองรับที่นี่ คุณยังเลือกไฟล์ด้วยตนเองได้

linux.import.discovery.detailsb1 = ดูเฉพาะไฟล์ที่อยู่ภายในโฟลเดอร์ที่คุณเลือกโดยตรงและรายชื่อไฟล์ภายในไฟล์ ZIP ในเครื่องที่อยู่ที่นั่น

linux.import.discovery.detailsb2 = ไม่อ่านเนื้อหาของรายการ ไม่แตกไฟล์บีบอัด และไม่ส่งชื่อไฟล์ เส้นทาง หรือรายการที่พบออกจากคอมพิวเตอร์เครื่องนี้

linux.import.discovery.detailsb3 = ข้ามไฟล์ที่อยู่บนคลาวด์เท่านั้น ไฟล์ที่กำลังดาวน์โหลด ไฟล์ที่ซ่อนไว้ ลิงก์ และไฟล์บีบอัดที่เข้ารหัสหรืออ่านไม่ได้

linux.import.discovery.detailsb4 = แยกต่างหากจากโฟลเดอร์ที่กำลังซิงก์อยู่ การปิดการตรวจสอบจะไม่กระทบโฟลเดอร์เหล่านั้น

linux.import.discovery.detailstoggle = สิ่งที่การตรวจสอบดู

linux.import.discovery.dismissedtoggle = ปิดไว้ ({ $count })

linux.import.discovery.emptyclean = ไม่พบไฟล์ส่งออกที่รองรับใน { $folder }

linux.import.discovery.emptypartial = ไม่พบไฟล์ส่งออกที่รองรับใน { $folder } แม้ว่าบางรายการจะไม่สามารถตรวจสอบได้

linux.import.discovery.heading = ค้นหาไฟล์ส่งออก

linux.import.discovery.issueaccess = แอป solstone เปิดรายการนี้ไม่ได้ ตรวจสอบสิทธิ์โฟลเดอร์หรือเลือกโฟลเดอร์อื่น

linux.import.discovery.issuechanged = รายการนี้เปลี่ยนไปตั้งแต่การตรวจสอบครั้งล่าสุด ตรวจดูรายละเอียดที่อัปเดตแล้วเลือกอีกครั้ง

linux.import.discovery.issuefailed = เตรียมรายการนี้เพื่อนำเข้าไม่ได้ ตรวจสอบอีกครั้งแล้วลองอีกรอบ

linux.import.discovery.issuegone = รายการนั้นไม่ได้อยู่ใน { $folder } แล้ว ตรวจสอบอีกครั้งเพื่อรีเฟรชรายการ

linux.import.discovery.issueunavailable = ไม่สามารถยืนยัน journal ของคุณสำหรับการนำเข้านี้ได้ ตรวจสอบการเชื่อมต่อ journal แล้วลองอีกครั้ง

linux.import.discovery.kindblogger = ไฟล์ส่งออก Blogger ที่เป็นไปได้

linux.import.discovery.kindchat = ไฟล์ส่งออกแชทที่เป็นไปได้

linux.import.discovery.kindenex = ไฟล์ส่งออก Evernote ที่เป็นไปได้

linux.import.discovery.kindgemini = ไฟล์ส่งออกกิจกรรม Gemini ที่เป็นไปได้

linux.import.discovery.kindhealth = ไฟล์ส่งออก Apple Health ที่เป็นไปได้

linux.import.discovery.kindjournal = ไฟล์ส่งออก Apple Journal ที่เป็นไปได้

linux.import.discovery.kindkeep = ไฟล์ส่งออก Google Keep ที่เป็นไปได้

linux.import.discovery.kindkeepblogger = ไฟล์ส่งออก Google Keep และ Blogger ที่เป็นไปได้

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = ZIP แบบผสม · การเลือกนี้จะนำไฟล์ทั้งหมดไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และ journal ของคุณจะลบสำเนาที่อัปโหลดเมื่อเสร็จสิ้น เว้นแต่จะเปิดเก็บไฟล์ต้นฉบับไว้สำหรับ Gemini

linux.import.discovery.mixedcaveattakeout = ZIP แบบผสม · การเลือกนี้จะนำไฟล์ทั้งหมดไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และ journal ของคุณจะลบสำเนาที่อัปโหลดเมื่อเสร็จสิ้น
linux.import.discovery.actionimportkeep = นำเข้า Google Keep…
linux.import.discovery.actionimportblogger = นำเข้า Blogger…
linux.import.discovery.actionimportkeepblogger = นำเข้า Google Keep และ Blogger…
linux.import.discovery.a11yimportkeep = นำเข้า Google Keep จาก { $name }
linux.import.discovery.a11yimportblogger = นำเข้า Blogger จาก { $name }
linux.import.discovery.a11yimportkeepblogger = นำเข้า Google Keep และ Blogger จาก { $name }
linux.import.discovery.reasonphotoskeep = รายชื่อใน ZIP ตรงกับ Google Photos และ Google Keep
linux.import.discovery.reasonphotosblogger = รายชื่อใน ZIP ตรงกับ Google Photos และ Blogger
linux.import.discovery.reasonphotoskeepblogger = รายชื่อใน ZIP ตรงกับ Google Photos, Google Keep และ Blogger
linux.import.discovery.mixedcaveatphotosdualkeep = การสแกนรูปภาพทำงานในตำแหน่งเดิมโดยไม่คัดลอกทั้งไฟล์ และนำเข้าเฉพาะรูปภาพที่น่าจดจำ หากต้องการนำเข้า Google Keep จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และจะนำเข้าเฉพาะ Google Keep
linux.import.discovery.mixedcaveatphotosdualblogger = การสแกนรูปภาพทำงานในตำแหน่งเดิมโดยไม่คัดลอกทั้งไฟล์ และนำเข้าเฉพาะรูปภาพที่น่าจดจำ หากต้องการนำเข้า Blogger จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และจะนำเข้าเฉพาะ Blogger
linux.import.discovery.mixedcaveatphotosdualkeepblogger = การสแกนรูปภาพทำงานในตำแหน่งเดิมโดยไม่คัดลอกทั้งไฟล์ และนำเข้าเฉพาะรูปภาพที่น่าจดจำ หากต้องการนำเข้า Google Keep และ Blogger จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า และจะนำเข้าเฉพาะ Google Keep และ Blogger
linux.import.discovery.mixedcaveatphotosnoteskeep = ZIP แบบผสม · หากคุณเลือกตัวเลือกนี้ จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep โดยไม่นำเข้า Google Photos เลย และ journal ของคุณจะนำสำเนาที่อัปโหลดออกเมื่อเสร็จสิ้น
linux.import.discovery.mixedcaveatphotosnotesblogger = ZIP แบบผสม · หากคุณเลือกตัวเลือกนี้ จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Blogger โดยไม่นำเข้า Google Photos เลย และ journal ของคุณจะนำสำเนาที่อัปโหลดออกเมื่อเสร็จสิ้น
linux.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP แบบผสม · หากคุณเลือกตัวเลือกนี้ จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep และ Blogger โดยไม่นำเข้า Google Photos เลย และ journal ของคุณจะนำสำเนาที่อัปโหลดออกเมื่อเสร็จสิ้น
linux.import.discovery.confirmwithphotoskeepsized = จะส่งไฟล์ขนาด { $size } ทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
linux.import.discovery.confirmwithphotoskeepunsized = จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
linux.import.discovery.confirmwithphotosbloggersized = จะส่งไฟล์ขนาด { $size } ทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Blogger โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
linux.import.discovery.confirmwithphotosbloggerunsized = จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Blogger โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
linux.import.discovery.confirmwithphotoskeepbloggersized = จะส่งไฟล์ขนาด { $size } ทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep และ Blogger โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
linux.import.discovery.confirmwithphotoskeepbloggerunsized = จะส่งทั้งไฟล์ (รวมถึง Google Photos) ไปยัง journal ของคุณเพื่อประมวลผลการนำเข้า ครั้งนี้จะนำเข้าเฉพาะ Google Keep และ Blogger โดยไม่นำเข้า Google Photos เลย journal ของคุณจะตรวจสอบไฟล์ และเมื่อนำเข้าเสร็จจะนำสำเนาที่อัปโหลดออกโดยอัตโนมัติ
linux.import.discovery.confirmbtnsendentire = ส่งทั้งไฟล์

linux.import.discovery.onetimeaccess = แอป solstone เปิด { $folder } ไม่ได้ ตรวจสอบสิทธิ์โฟลเดอร์ หรือเลือกโฟลเดอร์อื่น

linux.import.discovery.onetimecloudbody = ลองใช้โฟลเดอร์อื่นในคอมพิวเตอร์เครื่องนี้ หรือเลือกไฟล์ที่ส่งออกด้วยตัวเอง

linux.import.discovery.onetimecloudheadline = แอป solstone ตรวจสอบ { $folder } ไม่ได้

linux.import.discovery.otherheader = การตรวจสอบครั้งเดียว · { $folder }

linux.import.discovery.othersubnote = การตรวจสอบซ้ำจะยังคงอยู่ที่ { $repeatfolder }

linux.import.discovery.overlaponetime = { $folder } กำลังซิงก์อยู่ในโฟลเดอร์ด้วย การตรวจสอบไฟล์ส่งออกที่นี่แยกต่างหากและไม่กระทบการซิงก์ในโฟลเดอร์

linux.import.discovery.overlaprepeat = { $folder } กำลังซิงก์อยู่ในโฟลเดอร์ด้วย การตรวจสอบไฟล์ส่งออกที่นี่แยกต่างหาก การปิดส่วนนี้จะปล่อยให้ซิงก์ในโฟลเดอร์ต่อไป

linux.import.discovery.oversizechip = ใหญ่เกินไป

linux.import.discovery.oversizedetailsized = { $size } · ไฟล์นี้เกินขีดจำกัดการนำเข้า { $limit } หากบริการมีไฟล์ส่งออกขนาดเล็กกว่า ให้ขอไฟล์ที่เล็กกว่าแทน

linux.import.discovery.oversizedetailunsized = ไฟล์นี้เกินขีดจำกัดการนำเข้า { $limit } หากบริการมีไฟล์ส่งออกขนาดเล็กกว่า ให้ขอไฟล์ที่เล็กกว่าแทน

linux.import.discovery.pausedaccessbody = ซ่อนคำแนะนำก่อนหน้าแล้ว กู้คืนสิทธิ์การเข้าถึงหรือเลือกโฟลเดอร์อื่นเพื่อตรวจสอบต่อ

linux.import.discovery.pausedaccessheadline = หยุดการตรวจสอบชั่วคราว · แอป solstone เข้าถึง { $folder } ไม่ได้

linux.import.discovery.pausedcloudbody = ลองใช้โฟลเดอร์อื่นในคอมพิวเตอร์เครื่องนี้ หรือเลือกไฟล์ที่ส่งออกจาก { $folder } ด้วยตัวเอง

linux.import.discovery.pausedcloudheadline = หยุดการตรวจสอบชั่วคราว · แอป solstone ตรวจสอบ { $folder } ไม่ได้

linux.import.discovery.reasonblogger = รายชื่อใน ZIP ตรงกับไฟล์ส่งออก Blogger

linux.import.discovery.reasonchat = รายชื่อใน ZIP มี conversations.json journal ของคุณจะระบุว่าเป็น ChatGPT หรือ Claude

linux.import.discovery.reasonenex = ไฟล์ .enex

linux.import.discovery.reasongemini = รายชื่อใน ZIP ตรงกับไฟล์ส่งออกกิจกรรม Gemini

linux.import.discovery.reasonhealth = รายชื่อใน ZIP ตรงกับไฟล์ส่งออก Apple Health

linux.import.discovery.reasonjournalfolder = โฟลเดอร์ตรงกับโครงสร้างไฟล์ส่งออก Apple Journal

linux.import.discovery.reasonjournalzip = รายชื่อใน ZIP ตรงกับไฟล์ส่งออก Apple Journal

linux.import.discovery.reasonkeep = รายชื่อใน ZIP ตรงกับไฟล์ส่งออก Google Keep

linux.import.discovery.reasonkeepblogger = รายชื่อใน ZIP ตรงกับ Google Keep และ Blogger

linux.import.discovery.reasonmixedblogger = รายชื่อใน ZIP ตรงกับ Blogger ร่วมกับไฟล์อื่น

linux.import.discovery.reasonmixedgemini = รายชื่อใน ZIP ตรงกับกิจกรรม Gemini ร่วมกับไฟล์อื่น

linux.import.discovery.reasonmixedkeep = รายชื่อใน ZIP ตรงกับ Google Keep ร่วมกับไฟล์อื่น

linux.import.discovery.reasonmixedkeepblogger = รายชื่อใน ZIP ตรงกับ Google Keep และ Blogger ร่วมกับไฟล์อื่น

linux.import.discovery.repeatactiveidle = กำลังตรวจสอบ { $folder } โดยอัตโนมัติ

linux.import.discovery.repeatmeta = ตรวจสอบล่าสุด { $when }

linux.import.discovery.repeatmetapartial = ตรวจสอบล่าสุด { $when } · ข้ามบางรายการ

linux.import.discovery.repeatoptinempty = หากคุณขอไฟล์ส่งออกที่ยังมาไม่ถึง แอป solstone สามารถตรวจสอบ { $folder } อีกครั้งได้เมื่อแอปเริ่มทำงาน เมื่อคอมพิวเตอร์เครื่องนี้ตื่นขึ้น เมื่อคุณเปิดนำเข้า และประมาณทุก 15 นาทีขณะแอปทำงานอยู่ การตรวจสอบซ้ำจะดูรายชื่อไฟล์ในไฟล์ ZIP ในเครื่องที่นี่ด้วย และแสดงจำนวนบนนำเข้าเมื่อมีไฟล์ส่งออกใหม่เข้ามา

linux.import.discovery.repeatoptinenable = ตรวจสอบ { $folder } ต่อเนื่อง

linux.import.discovery.repeatoptinheading = ตรวจสอบ { $folder } ต่อเนื่องไหม?

linux.import.discovery.repeatoptinmatches = แอป solstone สามารถตรวจสอบ { $folder } อีกครั้งได้เมื่อแอปเริ่มทำงาน เมื่อคอมพิวเตอร์เครื่องนี้ตื่นขึ้น เมื่อคุณเปิดนำเข้า และประมาณทุก 15 นาทีขณะแอปทำงานอยู่ การตรวจสอบซ้ำจะดูรายชื่อไฟล์ในไฟล์ ZIP ในเครื่องที่นี่ด้วย ผลลัพธ์จากการตรวจสอบนี้จะยังอยู่เหมือนเดิม เฉพาะไฟล์ส่งออกใหม่ที่มาถึงภายหลังเท่านั้นที่จะแสดงจำนวนบนนำเข้า

linux.import.discovery.repeatoptinnotnow = ยังไม่ใช่ตอนนี้

linux.import.discovery.scopedefault = ตรวจสอบ { $folder } เพื่อหาไฟล์ส่งออกที่ journal ของคุณนำเข้าได้ การตรวจสอบจะอ่านชื่อไฟล์และรายชื่อไฟล์ภายในไฟล์ ZIP ในเครื่องที่อยู่ที่นั่น รวมถึงไฟล์ ZIP ที่ไม่เกี่ยวข้องด้วย เนื้อหาของรายการจะยังคงปิดอยู่ และไม่มีอะไรส่งไปยัง journal ของคุณจนกว่าคุณจะเลือกรายการ

linux.import.discovery.scopemanual = เลือกโฟลเดอร์ในเครื่องเพื่อตรวจสอบหาไฟล์ส่งออกที่ journal ของคุณนำเข้าได้ การตรวจสอบจะอ่านชื่อไฟล์และรายชื่อไฟล์ภายในไฟล์ ZIP ในเครื่องที่อยู่ที่นั่น รวมถึงไฟล์ ZIP ที่ไม่เกี่ยวข้องด้วย เนื้อหาของรายการจะยังคงปิดอยู่ และไม่มีอะไรส่งไปยัง journal ของคุณจนกว่าคุณจะเลือกรายการ

linux.import.discovery.skippedbody = แอป solstone ข้ามไฟล์บนคลาวด์เพื่อไม่ให้ดาวน์โหลดเอง รวมถึงไฟล์ที่กำลังดาวน์โหลด ลิงก์ รายการที่ซ่อนไว้ ไฟล์ ZIP ที่เข้ารหัสหรืออ่านไม่ได้ ไฟล์บีบอัดที่เกินขีดจำกัดรายการ และรายการที่เหลือหากโฟลเดอร์ขนาดใหญ่มากถึงขีดจำกัดการตรวจสอบ

linux.import.discovery.skippedcounted = { $count ->
   *[other] ข้าม { $count } รายการใน { $folder } ที่ไม่สามารถตรวจสอบได้
}

linux.import.discovery.skippedlimit = บางรายการใน { $folder } ไม่สามารถตรวจสอบได้

linux.import.discovery.skippedtoggle = เหตุผลที่บางรายการถูกข้าม

linux.import.discovery.splitgap = { $count ->
   *[other] ไม่พบส่วนที่ { $missing } ที่นี่ และไม่ทราบจำนวนส่วนทั้งหมด แอป solstone ไม่รวมส่วนต่างๆ โดยอัตโนมัติ
}

linux.import.discovery.splitguidance = หากต้องการนำเข้าอย่างเรียบร้อย ให้ขอไฟล์ส่งออก Google Takeout ขนาดเล็กกว่าที่มีเฉพาะผลิตภัณฑ์ที่คุณต้องการ

linux.import.discovery.splitheading = { $count ->
   *[other] ไฟล์ส่งออกแบบแบ่งส่วนที่เป็นไปได้ · พบ { $count } ส่วน
}

linux.import.discovery.splitunknown = { $count ->
   *[other] มีเพียงส่วนที่ { $parts } ที่นี่ และไม่ทราบจำนวนส่วนทั้งหมด แอป solstone ไม่รวมส่วนต่างๆ โดยอัตโนมัติ
}

linux.import.discovery.stopped = หยุดตรวจสอบ { $folder } แล้ว และล้างคำแนะนำและรายการที่ปิดไว้ที่บันทึกไว้แล้ว การนำเข้าที่คุณเลือกไปแล้วจะไม่ได้รับผลกระทบ

linux.import.discovery.switchbody = การตรวจสอบ { $oldfolder } จะหยุดลง และรายการที่ปิดไว้ที่บันทึกไว้จะถูกล้าง การนำเข้าที่คุณเลือกไปแล้วจะไม่ได้รับผลกระทบ

linux.import.discovery.switchconfirm = เปลี่ยนโฟลเดอร์

linux.import.discovery.switchheading = เปลี่ยนการตรวจสอบซ้ำไปที่ { $newfolder } ไหม?

linux.import.discovery.switchkeep = ใช้ { $oldfolder } ต่อ

linux.import.discovery.xdghome = ไม่ได้ตั้งค่าโฟลเดอร์ Downloads แยกต่างหากบนคอมพิวเตอร์เครื่องนี้ แอป solstone จะไม่ตรวจสอบโฟลเดอร์หลักทั้งหมดของคุณ เลือกโฟลเดอร์ที่ต้องการแทน

linux.import.tilediscovery = { $count ->
   *[other] ไฟล์ส่งออกที่เป็นไปได้ { $count } รายการ
}

linux.import.tilediscoverya11y = { $count ->
   *[other] นำเข้า ไฟล์ส่งออกที่เป็นไปได้ { $count } รายการ
}

linux.window.takeoutphotos.action.addmissingparts = เพิ่มส่วนที่ขาด…
linux.window.takeoutphotos.action.addmoreparts = เพิ่มส่วนอื่น…
linux.window.takeoutphotos.action.cancel = ยกเลิก
linux.window.takeoutphotos.action.cancelimport = ยกเลิกการนำเข้า
linux.window.takeoutphotos.action.cancelscan = ยกเลิกการสแกน
linux.window.takeoutphotos.action.chooseanotherfolder = เลือกโฟลเดอร์อื่น…
linux.window.takeoutphotos.action.choosearchives = เลือกส่วนของไฟล์เก็บถาวร…
linux.window.takeoutphotos.action.chooseexporttoresume = เลือกไฟล์ส่งออกเพื่อทำต่อ…
linux.window.takeoutphotos.action.choosefolder = เลือกโฟลเดอร์ที่แตกไฟล์แล้ว…
linux.window.takeoutphotos.action.close = ปิด
linux.window.takeoutphotos.action.dismiss = ปิด
linux.window.takeoutphotos.action.done = เสร็จสิ้น
linux.window.takeoutphotos.action.locateexport = ระบุตำแหน่งไฟล์ส่งออก…
linux.window.takeoutphotos.action.openreview = ตรวจทานใน journal ของคุณ
linux.window.takeoutphotos.action.openupdates = เปิดการอัปเดต
linux.window.takeoutphotos.action.remove = นำออก
linux.window.takeoutphotos.action.removea11y = นำ { $name } ออกจากรายการที่เลือก
linux.window.takeoutphotos.action.rescantoresume = สแกนอีกครั้งเพื่อทำต่อ
linux.window.takeoutphotos.action.scanagain = สแกนอีกครั้ง
linux.window.takeoutphotos.action.scanexport = สแกนไฟล์ส่งออก
linux.window.takeoutphotos.action.startfreshscan = เริ่มสแกนใหม่
linux.window.takeoutphotos.action.stophere = หยุดตรงนี้
linux.window.takeoutphotos.action.tryagain = ลองอีกครั้ง
linux.window.takeoutphotos.action.viewinjournal = ดูใน journal ของคุณ
linux.window.takeoutphotos.availability.featuredisabled = การสแกนรูปภาพจาก Google Takeout ยังไม่พร้อมใช้งานในบิลด์นี้ ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
linux.window.takeoutphotos.availability.markunconfirmed = ยืนยันเครื่องหมายของ journal ของคุณก่อนสแกนไฟล์ส่งออกจาก Google Takeout จะไม่มีข้อมูลใดส่งเข้า journal ของคุณจนกว่าคุณจะยืนยัน
linux.window.takeoutphotos.availability.offline = ตอนนี้เชื่อมต่อกับ journal ของคุณไม่ได้ แอป solstone ต้องให้ journal เลือกว่าจะนำเข้ารูปภาพที่น่าจดจำรูปใด ลองอีกครั้งเมื่อเชื่อมต่อแล้ว
linux.window.takeoutphotos.availability.serviceunavailable = ตอนนี้ใช้การสแกนรูปภาพจาก Google Takeout ไม่ได้ ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
linux.window.takeoutphotos.availability.unpaired = เชื่อมต่อกับ journal เพื่อนำเข้ารูปภาพจาก Google Takeout โดย journal ของคุณจะเลือกว่าจะนำเข้ารูปภาพที่น่าจดจำรูปใด
linux.window.takeoutphotos.cancelconfirm.heading = หยุดนำเข้ารูปภาพไหม?
linux.window.takeoutphotos.cancelconfirm.keepgoing = นำเข้าต่อ
linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
   *[other] รูปภาพ { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว และยังคงเชื่อมโยงไว้
}
linux.window.takeoutphotos.cancelconfirm.received = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้วและยังคงอยู่ที่นั่น คุณตรวจทานการนำเข้านี้หรือลบรูปภาพแต่ละรูปใน journal ได้
}
linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
   *[other] จะไม่นำเข้ารูปภาพที่เหลืออีก { $display } รูป
}
linux.window.takeoutphotos.cancelconfirm.stop = หยุดนำเข้ารูปภาพ
linux.window.takeoutphotos.cancelconfirm.untouched = ไฟล์ส่งออกของคุณไม่มีการเปลี่ยนแปลง
linux.window.takeoutphotos.cancelled.bodynone = ไม่ได้เพิ่มอะไรลงใน journal ของคุณ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.cancelled.heading = ยกเลิกการนำเข้าแล้ว
linux.window.takeoutphotos.cancelled.nomore = จะไม่มีรูปภาพเข้ามาเพิ่มอีก ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.cancelled.received = { $count ->
   *[other] รูปภาพ { $display } รูปที่มาถึงแล้วจะยังคงอยู่ใน journal ของคุณ
}
linux.window.takeoutphotos.cancelled.stoppedheading = หยุดการนำเข้าแล้ว
linux.window.takeoutphotos.completed.availability = { $count ->
   *[other] รูปภาพที่ journal ของคุณเก็บไว้จะปรากฏตามวันที่ถ่ายเมื่อ journal สร้างคำอธิบายให้รูปนั้นแล้ว
}
linux.window.takeoutphotos.completed.localdups = { $count ->
   *[other] ยุบรวมรายการที่เป็นสำเนาซ้ำในไฟล์ส่งออกนี้แล้ว { $display } รายการ โดยประมวลผลบนเครื่อง
}
linux.window.takeoutphotos.completed.maincopyplain = ไฟล์ส่งออกของคุณยังอยู่ที่เดิมเป็นสำเนาหลัก
linux.window.takeoutphotos.completed.maincopyreceived = ไฟล์ส่งออกของคุณยังอยู่ที่เดิมเป็นสำเนาหลัก คุณตรวจทานการนำเข้านี้หรือลบรูปภาพแต่ละรูปใน journal ของคุณได้
linux.window.takeoutphotos.completed.matched.allbody = { $count ->
   *[other] รูปภาพที่เลือกทั้งหมด { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว จึงเชื่อมโยงไว้โดยไม่เพิ่มสำเนาซ้ำ
}
linux.window.takeoutphotos.completed.matched.heading = รูปภาพจาก Google Takeout ตรงกับที่มีอยู่แล้ว
linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
   *[other] รูปภาพที่เลือก { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว จึงเชื่อมโยงไว้โดยไม่เพิ่มสำเนาซ้ำ
}
linux.window.takeoutphotos.completed.otherleftout = { $count ->
   *[other] รูปภาพที่เลือกอีก { $display } รูปเคยเว้นไว้ใน journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
linux.window.takeoutphotos.completed.othermatched = { $count ->
   *[other] รูปภาพที่เลือกอีก { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว จึงเชื่อมโยงไว้โดยไม่เพิ่มสำเนาซ้ำ
}
linux.window.takeoutphotos.completed.othersuppressed = { $count ->
   *[other] รูปภาพที่เลือกอีก { $display } รูปเคยนำออกจาก journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
linux.window.takeoutphotos.completed.received.heading = ได้รับรูปภาพจาก Google Takeout แล้ว
linux.window.takeoutphotos.completed.received.plain = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว
}
linux.window.takeoutphotos.completed.received.single = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว ({ $date })
}
linux.window.takeoutphotos.completed.received.span = รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว ({ $earliest } ถึง { $latest })
linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
   *[other] รูปภาพที่เลือกทั้งหมด { $display } รูปเคยเว้นไว้ใน journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
   *[other] รูปภาพที่เลือกทั้งหมด { $display } รูปเคยนำออกจาก journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
linux.window.takeoutphotos.completed.stayedout.heading = ไม่มีรูปภาพใหม่ที่เพิ่มเข้ามา
linux.window.takeoutphotos.destination = ปลายทาง
linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
   *[other] เคยเว้นไว้ใน journal ของคุณก่อนหน้านี้ { $display } รูป (ยังคงเว้นไว้)
}
linux.window.takeoutphotos.details.linked = { $count ->
   *[other] ตรงกับที่มีอยู่ใน journal ของคุณแล้ว { $display } รูป (เชื่อมโยงแล้ว)
}
linux.window.takeoutphotos.details.localdups = { $count ->
   *[other] ยุบรวมรายการสำเนาซ้ำในไฟล์ส่งออกแล้ว { $display } รายการ
}
linux.window.takeoutphotos.details.otherleftout = { $count ->
   *[other] เว้นรายการอื่นไว้ { $display } รายการ
}
linux.window.takeoutphotos.details.summary = รายละเอียดการนำเข้า
linux.window.takeoutphotos.details.suppressed = { $count ->
   *[other] เคยนำออกจาก journal ของคุณก่อนหน้านี้ { $display } รูป (ยังคงเว้นไว้)
}
linux.window.takeoutphotos.details.unreadable = { $count ->
   *[other] ข้ามรายการที่อ่านไม่ได้ { $display } รายการ
}
linux.window.takeoutphotos.details.unsupported = { $count ->
   *[other] ข้ามรูปภาพในรูปแบบที่ไม่รองรับ { $display } รูป
}
linux.window.takeoutphotos.empty.noeligible.body = แอป solstone ไม่พบรูปภาพ JPEG หรือ PNG ที่เข้าเงื่อนไขให้ตรวจสอบในไฟล์ส่งออกนี้ ไฟล์ส่งออกของคุณไม่มีการเปลี่ยนแปลง
linux.window.takeoutphotos.empty.noeligible.heading = ไม่มีรูปภาพที่เข้าเงื่อนไขให้ตรวจสอบ
linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
   *[other] ไม่พบรูปภาพที่น่าจดจำจากรูปภาพที่ตรวจสอบทั้งหมด { $display } รูป ไฟล์ส่งออกของคุณไม่มีการเปลี่ยนแปลง
}
linux.window.takeoutphotos.empty.nomemorable.heading = ไม่มีรูปภาพที่น่าจดจำให้นำเข้า
linux.window.takeoutphotos.empty.nophotos.body = แอป solstone ไม่พบไฟล์รูปภาพให้ตรวจสอบในไฟล์ส่งออกนี้ ไฟล์ส่งออกของคุณไม่มีการเปลี่ยนแปลง
linux.window.takeoutphotos.empty.nophotos.heading = ไม่พบรูปภาพให้ตรวจสอบ
linux.window.takeoutphotos.failed.archive.body = ส่วนของไฟล์เก็บถาวรอย่างน้อย 1 ส่วนดูเหมือนเสียหายหรือไม่สมบูรณ์ ดาวน์โหลดส่วนที่มีปัญหาใหม่หรือขอไฟล์ส่งออกใหม่จาก Google Takeout แล้วลองอีกครั้ง ไม่ได้คัดลอกข้อมูลใด ๆ
linux.window.takeoutphotos.failed.archive.bodypartial = ส่วนของไฟล์เก็บถาวรอย่างน้อย 1 ส่วนดูเหมือนเสียหายหรือไม่สมบูรณ์ ดาวน์โหลดส่วนที่มีปัญหาใหม่หรือขอไฟล์ส่งออกใหม่จาก Google Takeout แล้วสแกนอีกครั้งเพื่อนำเข้ารูปภาพที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.failed.archive.heading = อ่านไฟล์เก็บถาวรนี้ไม่ได้
linux.window.takeoutphotos.failed.encrypted.body = แอป solstone สแกนไฟล์เก็บถาวรที่ป้องกันด้วยรหัสผ่านไม่ได้ แตกไฟล์ออกก่อนแล้วเลือกโฟลเดอร์แทน ไม่ได้คัดลอกข้อมูลใด ๆ
linux.window.takeoutphotos.failed.encrypted.heading = อ่านไฟล์เก็บถาวรที่เข้ารหัสไม่ได้
linux.window.takeoutphotos.failed.folder.body = แอป solstone อ่านโฟลเดอร์นี้ไม่เสร็จ ตรวจสอบว่าในโฟลเดอร์มีไฟล์บนเครื่องที่อ่านได้ และไม่มีทางลัด ไฟล์ชื่อแทน หรือตัวยึดตำแหน่งของไฟล์บนคลาวด์แบบออนไลน์เท่านั้น แล้วลองอีกครั้ง ไม่ได้คัดลอกข้อมูลใด ๆ
linux.window.takeoutphotos.failed.folder.bodypartial = แอป solstone อ่านโฟลเดอร์นี้ไม่เสร็จ ตรวจสอบว่าในโฟลเดอร์มีไฟล์บนเครื่องที่อ่านได้ และไม่มีทางลัด ไฟล์ชื่อแทน หรือตัวยึดตำแหน่งของไฟล์บนคลาวด์แบบออนไลน์เท่านั้น แล้วสแกนอีกครั้งเพื่อนำเข้ารูปภาพที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.failed.folder.heading = อ่านโฟลเดอร์ไฟล์ส่งออกนี้ไม่ได้
linux.window.takeoutphotos.failed.generic.body = เกิดข้อผิดพลาดก่อนการนำเข้าจะเสร็จสิ้น ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
linux.window.takeoutphotos.failed.generic.bodypartial = เกิดข้อผิดพลาดก่อนการนำเข้าจะเสร็จสิ้น ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.failed.generic.heading = นำเข้ารูปภาพจาก Google Takeout ไม่เสร็จ
linux.window.takeoutphotos.failed.limit.body = ไฟล์ส่งออกนี้มีจำนวนไฟล์หรือปริมาณข้อมูลมากเกินกว่าจะนำเข้าจากตำแหน่งเดิมได้ในครั้งเดียว ขอไฟล์ส่งออกฉบับสมบูรณ์ที่มีขอบเขตแคบลงจาก Google Takeout แทนการเว้นส่วนที่มีหมายเลขกำกับไว้ ไม่ได้คัดลอกข้อมูลใด ๆ
linux.window.takeoutphotos.failed.limit.bodypartial = ไฟล์ส่งออกนี้เกินขีดจำกัดสำหรับการนำเข้าครั้งเดียวจากตำแหน่งเดิม ขอไฟล์ส่งออกฉบับสมบูรณ์ที่มีขอบเขตแคบลงจาก Google Takeout แทนการเว้นส่วนที่มีหมายเลขกำกับไว้ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.failed.limit.heading = ไฟล์ส่งออกใหญ่เกินกว่าจะนำเข้าในครั้งเดียว
linux.window.takeoutphotos.failed.limittgz.body = ไฟล์ส่งออก TGZ นี้เกินขีดจำกัดของการนำเข้าแบบ TGZ แตกไฟล์ออกก่อนแล้วเลือกโฟลเดอร์ หรือขอไฟล์ส่งออก ZIP หรือไฟล์ส่งออกฉบับสมบูรณ์ที่มีขอบเขตแคบลงจาก Google Takeout ไม่ได้คัดลอกข้อมูลใด ๆ
linux.window.takeoutphotos.failed.limittgz.bodypartial = ไฟล์ส่งออก TGZ นี้เกินขีดจำกัดของการนำเข้าแบบ TGZ แตกไฟล์ออกก่อนแล้วเลือกโฟลเดอร์ หรือขอไฟล์ส่งออก ZIP หรือไฟล์ส่งออกฉบับสมบูรณ์ที่มีขอบเขตแคบลงจาก Google Takeout เพื่อนำเข้ารูปภาพที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.failed.limittgz.heading = ไฟล์ส่งออกใหญ่เกินกว่าจะนำเข้าแบบ TGZ
linux.window.takeoutphotos.failed.space.body = เพิ่มพื้นที่ว่างในตำแหน่งที่เก็บ journal ของคุณ แล้วเริ่มใหม่อีกครั้ง ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.failed.space.bodypartial = เพิ่มพื้นที่ว่างในตำแหน่งที่เก็บ journal ของคุณ แล้วสแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเพื่อนำเข้าส่วนที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.failed.space.heading = พื้นที่ไม่พอสำหรับ journal ของคุณ
linux.window.takeoutphotos.heading = รูปภาพจาก Google Takeout
linux.window.takeoutphotos.how.b1 = แอป solstone อ่านข้อมูลบนเครื่องจากส่วนต่าง ๆ ของไฟล์ ZIP หรือ TGZ ของคุณ หรือจากโฟลเดอร์ไฟล์ส่งออกที่แตกไฟล์แล้ว โดยอ่านวันที่และตำแหน่งของรูปภาพ สถานะรายการโปรด และข้อมูลที่ระบุว่าแต่ละรายการเป็นภาพหน้าจอ เป็นรูปภาพที่แชร์ หรืออยู่ในถังขยะหรือไม่
linux.window.takeoutphotos.how.b2 = journal ของคุณใช้เฉพาะรายละเอียดเหล่านั้นในการเลือกรูปภาพที่น่าจดจำสำหรับแต่ละวัน พาธไฟล์ ชื่อไฟล์ ชื่ออัลบั้ม และรายชื่อผู้คนยังคงอยู่บนคอมพิวเตอร์เครื่องนี้
linux.window.takeoutphotos.how.b3 = จะไม่มีรูปภาพใดเข้าสู่ journal ของคุณจนกว่าคุณจะยืนยัน และหลังจากนั้นจะนำเข้าเฉพาะสำเนาขนาดเล็กของรูปภาพที่เลือกเท่านั้น
linux.window.takeoutphotos.how.b4 = จะเว้นรูปภาพที่แชร์ไว้หากคุณไม่ได้ทำเครื่องหมายรูปนั้นเป็นรายการโปรด
linux.window.takeoutphotos.how.b5 = เวอร์ชันนี้อ่านรูปภาพ JPEG และ PNG โดยจะข้ามวิดีโอ ส่วนรูปภาพในรูปแบบอื่น เช่น HEIC จะข้ามและนับจำนวนไว้
linux.window.takeoutphotos.how.b6 = หลังจากที่คุณยืนยัน ระบบต้องอ่านไฟล์เก็บถาวร TGZ บนเครื่องอีกรอบเพื่อนำเข้ารูปภาพที่เลือก
linux.window.takeoutphotos.how.b7 = ระบบไม่ดาวน์โหลดตัวยึดตำแหน่งของไฟล์บนคลาวด์แบบออนไลน์เท่านั้น ไม่ลงชื่อเข้าใช้ Google และไม่ตรวจสอบไฟล์ส่งออกของคุณซ้ำ ๆ เอง
linux.window.takeoutphotos.how.trigger = การสแกนทำงานอย่างไร
linux.window.takeoutphotos.interrupted.changedheading = พักอยู่ · ไฟล์ส่งออกเปลี่ยนไป
linux.window.takeoutphotos.interrupted.changedscanbody = เนื่องจากไฟล์ส่งออกเปลี่ยนไประหว่างสแกน ให้เริ่มสแกนใหม่ ไม่มีข้อมูลใดเข้าสู่ journal ของคุณ
linux.window.takeoutphotos.interrupted.changedtransferbody = เนื่องจากไฟล์ส่งออกเปลี่ยนไปหลังจากสแกน ให้เริ่มสแกนใหม่เพื่อนำเข้ารูปภาพที่เหลือ
linux.window.takeoutphotos.interrupted.errorbodyinplace = มีบางอย่างขัดจังหวะการนำเข้านี้ก่อนเสร็จสิ้น สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งและยืนยันใหม่เพื่อนำเข้ารูปภาพที่เหลือ
linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งและยืนยันใหม่เพื่อนำเข้ารูปภาพที่เหลือ
linux.window.takeoutphotos.interrupted.errorbodyrechoose = มีบางอย่างขัดจังหวะการนำเข้านี้ก่อนเสร็จสิ้น เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้ารูปภาพที่เหลือ
linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้ารูปภาพที่เหลือ
linux.window.takeoutphotos.interrupted.missingbody = เชื่อมต่อไดรฟ์อีกครั้งหรือระบุตำแหน่งไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงเพื่อสแกนซ้ำและนำเข้าส่วนที่เหลือให้เสร็จ
linux.window.takeoutphotos.interrupted.missingheading = ทำต่อไม่ได้ · ไม่พบไฟล์ส่งออก
linux.window.takeoutphotos.interrupted.offlineautobody = จะทำต่อโดยอัตโนมัติหาก journal ของคุณเชื่อมต่อใหม่ก่อนรอบนี้หมดอายุ มิฉะนั้นคุณสแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเพื่อทำให้เสร็จได้
linux.window.takeoutphotos.interrupted.offlineautoheading = พักอยู่ · กำลังรอ journal ของคุณ
linux.window.takeoutphotos.interrupted.offlinemanualheading = พักอยู่ · เชื่อมต่อกับ journal ไม่ได้
linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = เชื่อมต่อกับ journal ของคุณไม่ได้ เมื่อเชื่อมต่อใหม่แล้ว ให้สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งและยืนยันใหม่เพื่อนำเข้ารูปภาพที่เหลือ
linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = เชื่อมต่อกับ journal ของคุณไม่ได้ เมื่อเชื่อมต่อใหม่แล้ว ให้เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้ารูปภาพที่เหลือ
linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
   *[other] เหลือรูปภาพที่ต้องนำเข้าอีก { $display } รูป สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งและยืนยันใหม่เพื่อนำเข้าส่วนที่เหลือ
}
linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
   *[other] เหลือรูปภาพที่ต้องนำเข้าอีก { $display } รูป เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงของคุณอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้าส่วนที่เหลือ
}
linux.window.takeoutphotos.interrupted.restartbodyunknown = การนำเข้าครั้งก่อนของคุณยังไม่เสร็จ เลือกไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเพื่อสแกนซ้ำและยืนยันการนำเข้ารูปภาพที่เหลือ
linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
   *[other] พักการนำเข้าอยู่ที่ { $doneDisplay } จาก { $totalDisplay } รูปที่เลือก
}
linux.window.takeoutphotos.interrupted.restartheadingplain = พักการนำเข้าแล้ว
linux.window.takeoutphotos.interrupted.scanbody = ไม่มีข้อมูลใดเข้าสู่ journal ของคุณ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.interrupted.scanheading = สแกนไม่เสร็จ
linux.window.takeoutphotos.issue.cloud.body = เพื่อไม่ให้เกิดการดาวน์โหลด แอป solstone จะไม่เปิดตัวยึดตำแหน่งของไฟล์บนคลาวด์แบบออนไลน์เท่านั้น ดาวน์โหลดไฟล์ส่งออกทั้งชุดลงเครื่องก่อน แล้วเลือกอีกครั้ง
linux.window.takeoutphotos.issue.cloud.heading = { $count ->
   *[other] ไฟล์ { $display } ไฟล์ยังไม่ได้ดาวน์โหลดลงคอมพิวเตอร์เครื่องนี้
}
linux.window.takeoutphotos.issue.gap.bodyplural = Google Takeout อาจเก็บรูปภาพกับไฟล์ที่ระบุวันที่ถ่ายไว้คนละส่วน เพิ่มส่วน { $missing } ก่อนสแกนเพื่อให้จับคู่รูปภาพกับไฟล์นั้นได้แม้จะอยู่คนละส่วนกัน
linux.window.takeoutphotos.issue.gap.bodysingular = Google Takeout อาจเก็บรูปภาพกับไฟล์ที่ระบุวันที่ถ่ายไว้คนละส่วน เพิ่มส่วน { $missing } ก่อนสแกนเพื่อให้จับคู่รูปภาพกับไฟล์นั้นได้แม้จะอยู่คนละส่วนกัน
linux.window.takeoutphotos.issue.gap.headingplural = ขาดส่วน { $missing }
linux.window.takeoutphotos.issue.gap.headingsingular = ขาดส่วน { $missing }
linux.window.takeoutphotos.issue.location.body = เลือกไฟล์หรือโฟลเดอร์จากไดรฟ์บนเครื่อง ไม่ใช่ทางลัด ไฟล์ชื่อแทน หรือโฟลเดอร์บนเครือข่าย ไม่ได้คัดลอกข้อมูลใด ๆ
linux.window.takeoutphotos.issue.location.heading = ไม่รองรับตำแหน่งที่จัดเก็บไฟล์ส่งออกนี้
linux.window.takeoutphotos.issue.mixed.body = เลือกส่วน ZIP หรือ TGZ ที่มีหมายเลขกำกับไม่ซ้ำกันจากไฟล์ส่งออก Google Takeout ชุดเดียวกัน
linux.window.takeoutphotos.issue.mixed.heading = สแกนส่วนเหล่านี้ร่วมกันไม่ได้
linux.window.takeoutphotos.issue.notphotos.body = แอป solstone ไม่พบไฟล์ส่งออกของ Google Photos ในรายการที่คุณเลือก ไฟล์ของคุณไม่มีการเปลี่ยนแปลง
linux.window.takeoutphotos.issue.notphotos.bodysuggested = ดูเหมือนนี่จะเป็น { $kind } ไม่ใช่ Google Photos ให้เลือกด้วย "เลือกไฟล์…" แทน
linux.window.takeoutphotos.issue.notphotos.heading = ไม่พบ Google Photos ที่นี่
linux.window.takeoutphotos.issue.pickerlimit.body = เลือกส่วนของไฟล์เก็บถาวรได้ครั้งละไม่เกิน 128 ส่วน ระบบจึงล้างรายการที่เลือกครั้งนี้แล้ว รวมถึงส่วนที่เลือกไว้ก่อนหน้านี้ด้วย เลือกใหม่ทีละชุด ชุดละไม่เกิน 128 ส่วน โดยใช้ "เพิ่มส่วนอื่น…" จนครบทุกส่วน แล้วจึงเริ่มสแกนทั้งหมดในครั้งเดียว ขีดจำกัดนี้ไม่ได้หมายความว่าคุณต้องขอไฟล์ส่งออกใหม่ การนำเข้าครั้งก่อน ๆ และการนำเข้าที่พักไว้จะยังคงอยู่เหมือนเดิม
linux.window.takeoutphotos.issue.pickerlimit.heading = เลือกส่วนของไฟล์เก็บถาวรพร้อมกันมากเกินไป
linux.window.takeoutphotos.issue.unreadable.body = แอป solstone เปิดไฟล์ส่งออกชุดนี้บนเครื่องไม่ได้ ตรวจสอบว่าอ่านไฟล์จากไดรฟ์บนเครื่องได้ แล้วลองอีกครั้ง ไม่ได้คัดลอกข้อมูลใด ๆ
linux.window.takeoutphotos.issue.unreadable.heading = อ่านรายการที่คุณเลือกไม่ได้
linux.window.takeoutphotos.picker.helper = เลือกส่วน ZIP หรือ TGZ ทั้งหมดจากไฟล์ส่งออกชุดเดียว หรือเลือกโฟลเดอร์ Google Takeout ที่แตกไฟล์แล้ว
linux.window.takeoutphotos.preparing.archives = { $count ->
   *[other] เลือกไฟล์เก็บถาวรแล้ว { $display } ส่วน ({ $size })
}
linux.window.takeoutphotos.preparing.folder = โฟลเดอร์ไฟล์ส่งออกที่แตกไฟล์แล้ว: { $folder }
linux.window.takeoutphotos.preparing.tgznote = ระบบอ่านส่วน TGZ ตั้งแต่ต้นจนจบ จึงต้องอ่านไฟล์เก็บถาวรบนเครื่อง 1 รอบตอนสแกน และอีก 1 รอบตอนนำเข้ารูปภาพที่เลือก
linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
   *[other] เลือกส่วน { $parts } แล้ว Google Takeout ไม่ระบุว่าไฟล์ส่งออกมีทั้งหมดกี่ส่วน หากมีส่วนที่ยังไม่ได้เลือก ให้เพิ่มก่อนสแกน
}
linux.window.takeoutphotos.prescan.disclosure = ไฟล์ส่งออกของคุณยังอยู่ที่เดิมและเป็นสำเนาหลักต่อไป แอป solstone จะไม่คัดลอกไฟล์เก็บถาวรทั้งชุด และจะนำเข้าเฉพาะสำเนาขนาดเล็กของรูปภาพที่น่าจดจำเท่านั้น การอ่านไฟล์ส่งออกขนาดใหญ่บนเครื่องอาจใช้เวลาสักพัก
linux.window.takeoutphotos.recap.leftout = { $count ->
   *[other] รูปภาพที่เลือก { $display } รูปเคยเว้นไว้ใน journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
linux.window.takeoutphotos.recap.matched = { $count ->
   *[other] รูปภาพที่เลือก { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว และยังคงเชื่อมโยงไว้
}
linux.window.takeoutphotos.recap.none = ยังไม่มีรูปภาพใหม่มาถึง
linux.window.takeoutphotos.recap.received = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว และยังคงอยู่ที่นั่น
}
linux.window.takeoutphotos.recap.suppressed = { $count ->
   *[other] รูปภาพที่เลือก { $display } รูปเคยนำออกจาก journal ของคุณก่อนหน้านี้ และยังคงเว้นไว้
}
linux.window.takeoutphotos.review.body = สแกนเสร็จแล้ว ตรวจทานรูปภาพที่เลือก ช่วงวันที่ และรายละเอียดใน journal ของคุณก่อนที่จะมีรายการใดเข้ามา ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.review.bodyresuming = สแกนไฟล์ส่งออกที่ยังไม่เปลี่ยนแปลงอีกครั้งเสร็จแล้ว ยืนยันใน journal ของคุณเพื่อนำเข้ารูปภาพที่เหลือ ไฟล์ส่งออกของคุณยังอยู่ที่เดิม
linux.window.takeoutphotos.review.heading = พร้อมให้ตรวจทานใน journal ของคุณ
linux.window.takeoutphotos.review.headingresuming = พร้อมให้ยืนยันใน journal ของคุณ
linux.window.takeoutphotos.scan.localdetail = กำลังอ่านรายละเอียดรูปภาพและจับคู่วันที่กับแต่ละรูปบนเครื่อง ยังไม่ได้นำเข้ารูปภาพ
linux.window.takeoutphotos.scan.localheading = กำลังสแกนไฟล์ส่งออกของคุณในตำแหน่งเดิม…
linux.window.takeoutphotos.scan.partcounter = ส่วนที่ { $done } จาก { $total }
linux.window.takeoutphotos.scan.photoschecked = { $count ->
   *[other] ตรวจสอบรูปภาพแล้ว { $display } รูป
}
linux.window.takeoutphotos.scan.photosfound = { $count ->
   *[other] พบรูปภาพ { $display } รูป
}
linux.window.takeoutphotos.scan.selectingdetail = journal ของคุณกำลังเลือกรูปภาพสำหรับแต่ละวันโดยใช้รายละเอียดเหล่านั้น ยังไม่ได้นำเข้ารูปภาพ
linux.window.takeoutphotos.scan.selectingheading = กำลังเลือกรูปภาพที่น่าจดจำร่วมกับ journal ของคุณ…
linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
   *[other] ข้ามรายการที่อ่านไม่ได้ { $display } รายการ
}
linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
   *[other] ข้ามรูปภาพในรูปแบบที่ไม่รองรับ { $display } รูป
}
linux.window.takeoutphotos.tile.attention = รูปภาพจาก Google Takeout · เปิด "นำเข้า" เพื่อดูเหตุผล
linux.window.takeoutphotos.tile.paused = รูปภาพจาก Google Takeout
linux.window.takeoutphotos.tile.review = ตรวจทานรูปภาพจาก Google Takeout
linux.window.takeoutphotos.tile.scanning = รูปภาพจาก Google Takeout
linux.window.takeoutphotos.tile.scanningword = กำลังสแกน
linux.window.takeoutphotos.tile.sending = { $count ->
   *[other] รูปภาพจาก Google Takeout { $doneDisplay } จาก { $totalDisplay } รูป
}
linux.window.takeoutphotos.transfer.arrived = { $count ->
   *[other] รูปภาพ { $display } รูปมาถึง journal ของคุณแล้ว
}
linux.window.takeoutphotos.transfer.availability = รูปภาพที่ journal ของคุณเก็บไว้จะปรากฏตามวันที่ถ่ายเมื่อ journal สร้างคำอธิบายให้รูปนั้นแล้ว
linux.window.takeoutphotos.transfer.heading = กำลังนำเข้ารูปภาพที่เลือก…
linux.window.takeoutphotos.transfer.linked = { $count ->
   *[other] รูปภาพ { $display } รูปตรงกับรูปที่มีอยู่ใน journal ของคุณแล้ว จึงเชื่อมโยงไว้โดยไม่เพิ่มสำเนาซ้ำ
}
linux.window.takeoutphotos.transfer.progressarrived = { $count ->
   *[other] รูปภาพ { $doneDisplay } จาก { $totalDisplay } รูปมาถึง journal ของคุณแล้ว
}
linux.window.takeoutphotos.transfer.progressfinished = { $count ->
   *[other] เสร็จแล้ว { $doneDisplay } จาก { $totalDisplay } รูปที่เลือก
}
linux.window.takeoutphotos.transfer.tgznote = กำลังอ่านรูปภาพที่เลือกจากไฟล์เก็บถาวร TGZ ของคุณบนเครื่อง
linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
   *[other] ข้ามรายการที่อ่านไม่ได้ { $display } รายการระหว่างสแกน
}
linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
   *[other] ข้ามรูปภาพในรูปแบบที่ไม่รองรับ { $display } รูประหว่างสแกน
}
linux.window.takeoutphotos.unsupported.body = journal ของคุณต้องอัปเดตก่อนจึงจะเลือกรูปภาพจากการสแกน Google Takeout ในตำแหน่งเดิมได้ ไฟล์ส่งออกของคุณยังอยู่ที่เดิมโดยไม่มีการคัดลอก
linux.window.takeoutphotos.unsupported.heading = อัปเดต journal ของคุณเพื่อนำเข้ารูปภาพจาก Google Takeout
linux.window.takeoutphotos.discovery.kindphotos = อาจเป็นไฟล์ส่งออกจาก Google Photos
linux.window.takeoutphotos.discovery.kindphotosmixedzip = อาจเป็นไฟล์ส่งออกจาก Google Photos · ไฟล์ ZIP แบบผสม
linux.window.takeoutphotos.discovery.kindphotosmixedexport = อาจเป็นไฟล์ส่งออกจาก Google Photos · ไฟล์ส่งออกแบบผสม
linux.window.takeoutphotos.discovery.reasonphotos = รายการในไฟล์ ZIP ตรงกับ Google Photos
linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
   *[other] รายการในไฟล์ ZIP { $display } ส่วนตรงกับ Google Photos
}
linux.window.takeoutphotos.discovery.guarantee = สแกนในตำแหน่งเดิม ไม่คัดลอกไฟล์เก็บถาวรทั้งชุด นำเข้าเฉพาะรูปภาพที่น่าจดจำ และไฟล์ส่งออกของคุณยังคงเป็นสำเนาหลัก
linux.window.takeoutphotos.discovery.mixedcaveat = ที่นี่จะไม่นำเข้าผลิตภัณฑ์อื่นของ Google Takeout ในไฟล์ส่งออกนี้ หากต้องการนำเข้าผลิตภัณฑ์อื่นของ Google Takeout ที่รองรับ ให้ขอไฟล์ส่งออกแยกต่างหากที่ไม่มี Google Photos
linux.window.takeoutphotos.discovery.action.scanphotos = สแกนรูปภาพ…
linux.window.takeoutphotos.discovery.a11y.scanphotos = ตรวจทานและสแกนรูปภาพจาก { $name }
linux.import.recent.arrived.plain.a11y = { $name } ส่งถึง journal ของคุณแล้ว { $when }
linux.import.recent.complete = นำเข้าเสร็จแล้ว
linux.import.recent.complete.rel = นำเข้าเสร็จแล้ว · { $when }
linux.import.recent.complete.a11y = { $name } นำเข้าเสร็จแล้ว { $when } เปิดใน journal ของคุณ
linux.import.recent.complete.plain.a11y = { $name } นำเข้าเสร็จแล้ว { $when }
linux.import.recent.failed = นำเข้าไม่สำเร็จ
linux.import.recent.failed.rel = นำเข้าไม่สำเร็จ · { $when }
linux.import.recent.failed.a11y = { $name } นำเข้าไม่สำเร็จ { $when } เปิดใน journal ของคุณ
linux.import.recent.failed.plain.a11y = { $name } นำเข้าไม่สำเร็จ { $when }

linux.pair.insecurerelay = ลิงก์นี้ใช้ที่อยู่รีเลย์ที่ไม่มี HTTPS รับลิงก์จับคู่ใหม่จาก journal ของคุณ

linux.pair.abandon = เริ่มการจับคู่ใหม่ไหม?

linux.pair.abandonbody = การเริ่มใหม่จะล้างการจับคู่ที่ยังไม่เสร็จที่นี่ คุณจะต้องใช้ลิงก์ใหม่จาก journal ของคุณ

linux.pair.alreadypaired = คอมพิวเตอร์เครื่องนี้จับคู่อยู่แล้ว การจับคู่ปัจจุบันของคุณไม่เปลี่ยนแปลง

linux.pair.checking = กำลังตรวจสอบการเชื่อมต่อ…

linux.pair.cleared = ล้างการจับคู่ที่ยังไม่เสร็จบนคอมพิวเตอร์เครื่องนี้แล้ว รับลิงก์จับคู่ใหม่จาก journal ของคุณ

linux.pair.compare = เปรียบเทียบรูปภาพทั้งสองรูป สีและมุมของรูป และคำทั้งสองคำ กับเครื่องหมายในหน้าเครือข่ายของ journal ของคุณ

linux.pair.connected = เชื่อมต่อกับ journal ของคุณแล้ว

linux.pair.details = เครื่องหมายแบบเต็ม

linux.pair.disconnect = ยกเลิกการเชื่อมต่อคอมพิวเตอร์เครื่องนี้

linux.pair.disconnectbody = สิ่งที่ส่งถึง journal ของคุณแล้วจะยังอยู่ที่นั่น จะไม่มีอะไรจากคอมพิวเตอร์เครื่องนี้เข้าสู่ journal ของคุณอีก และสิ่งที่ยังรอจะส่งไปยัง journal ถัดไปที่คุณจับคู่ journal ของคุณอาจยังแสดงคอมพิวเตอร์เครื่องนี้อยู่ในรายการจนกว่าคุณจะนำออกที่นั่น

linux.pair.disconnectfailed = ยกเลิกการเชื่อมต่อคอมพิวเตอร์เครื่องนี้ให้เสร็จไม่ได้ เริ่มแอป solstone ใหม่แล้วตรวจสอบการจับคู่ของคุณ

linux.pair.disconnectfirst = คอมพิวเตอร์เครื่องนี้จับคู่อยู่แล้ว ยกเลิกการเชื่อมต่อคอมพิวเตอร์เครื่องนี้ก่อนเพื่อจับคู่กับ journal ใหม่ การจับคู่ปัจจุบันของคุณไม่เปลี่ยนแปลง

linux.pair.disconnecttitle = ยกเลิกการเชื่อมต่อคอมพิวเตอร์เครื่องนี้ไหม?

linux.pair.ended = การจับคู่นี้สิ้นสุดแล้ว

linux.pair.endedbody = อุปกรณ์นี้ต้องจับคู่ใหม่เพื่อเชื่อมต่อกับ journal ของคุณ

linux.pair.incompatible = คอมพิวเตอร์เครื่องนี้มีการจับคู่ที่บันทึกไว้แล้วซึ่งแทนที่ที่นี่ไม่ได้ การจับคู่ปัจจุบันของคุณไม่เปลี่ยนแปลง

linux.pair.incomplete = เครื่องหมายต้องมีสี รูปภาพ และมุมครบทั้งสองชุด แล้วตามด้วยคำทั้งสองคำ

linux.pair.intact = การจับคู่ปัจจุบันของคุณไม่เปลี่ยนแปลง

linux.pair.interrupted = การจับคู่หยุดลงก่อนที่คุณจะได้ตรวจสอบเครื่องหมาย เปิดลิงก์ใหม่จาก journal ของคุณ

linux.pair.invalid = ลิงก์จับคู่นี้ใช้ไม่ได้ รับลิงก์ใหม่จาก journal ของคุณ

linux.pair.keep = เก็บความพยายามนี้ไว้

linux.pair.keeppaired = คงการจับคู่ไว้

linux.pair.link = ใช้ลิงก์ใหม่

linux.pair.local = จับคู่กับ journal บนคอมพิวเตอร์เครื่องนี้ไหม?

linux.pair.localcheck = ตรวจสอบเครื่องหมายในหน้าเครือข่ายของ journal ของคุณก่อนจับคู่

linux.pair.localfail = ยืนยัน journal บนคอมพิวเตอร์เครื่องนี้ไม่ได้ เปิด journal ของคุณภายใต้บัญชีเข้าสู่ระบบคอมพิวเตอร์เดียวกัน แล้วลองอีกครั้ง

linux.pair.localmismatch = journal บนคอมพิวเตอร์เครื่องนี้ไม่ตรงกับลิงก์จับคู่ เริ่มใหม่จาก journal ของคุณ

linux.pair.mismatch = เครื่องหมายไม่ตรงกัน รับลิงก์จับคู่ใหม่จาก journal ของคุณ

linux.pair.nothingtoclear = ไม่มีการจับคู่ที่ยังไม่เสร็จให้ล้าง

linux.pair.pending = ความคืบหน้าของคุณอยู่บนอุปกรณ์นี้ ลองอีกครั้งเพื่อจับคู่ให้เสร็จ

linux.pair.restart = เริ่มการจับคู่ใหม่

linux.pair.retained = การจับคู่ของคุณยังอยู่บนอุปกรณ์นี้ ตรวจสอบว่า journal ของคุณกำลังทำงานอยู่แล้วลองอีกครั้ง

linux.pair.stopapp = หยุดแอป solstone ก่อนเรียกใช้คำสั่งนี้ แล้วเปิดแอปอีกครั้งหลังจากนั้น

linux.pair.storage = อ่านหรือบันทึกรายละเอียดการจับคู่บนคอมพิวเตอร์เครื่องนี้ไม่ได้

linux.pair.terminal = ป้อนเครื่องหมายแบบเต็มจากหน้าเครือข่ายของ journal ของคุณ คุณพิมพ์เฉพาะคำและตัวเลขตามลำดับโดยคั่นด้วยช่องว่างได้

linux.pair.unfinished = ยังไม่ได้ยืนยันการจับคู่

linux.pair.unknown = ยืนยันการเชื่อมต่อไม่ได้

linux.pair.unreadable = แสดงเครื่องหมายของ journal ของคุณไม่ได้ ลองอีกครั้งก่อนจับคู่
linux.addmore.localclaudecodedesc = สิ่งที่คุณพิมพ์ใน Claude Code คำตอบก่อนหน้า และคำตอบสุดท้ายของแต่ละเซสชัน
linux.addmore.localcodexdesc = สิ่งที่คุณพิมพ์ใน Codex คำตอบก่อนหน้า และคำตอบสุดท้ายของแต่ละเซสชัน
linux.agents.automationwarning = ใช้เฉพาะกับเซสชันที่คุณพิมพ์ด้วยตัวเองเท่านั้น หลีกเลี่ยงการใช้หากมีเครื่องมืออื่นควบคุมหรือครอบ { $agent } อยู่ตรงนี้ เพราะข้อมูลป้อนเข้าอัตโนมัติมีลักษณะเหมือนที่คุณพิมพ์
linux.agents.checking = กำลังตรวจสอบเซสชัน…
linux.agents.checkingdetail = กำลังตรวจสอบเซสชัน { $agent } ของคุณ…
linux.agents.choicehelper = เมื่อเลือก "เปิดไว้ต่อ" ประวัติที่มีอยู่จะเข้า journal ของคุณและแหล่งข้อมูลจะยังเปิดไว้สำหรับเซสชันใหม่ เมื่อเลือก "นำเข้าครั้งเดียว" คุณจะนำเข้าประวัติที่มีอยู่ครั้งเดียวแล้วแหล่งข้อมูลจะยังปิดอยู่
linux.agents.claudecodebreath = แอป solstone รับสิ่งที่คุณพิมพ์ใน Claude Code พร้อมคำตอบก่อนหน้า และคำตอบสุดท้ายของแต่ละเซสชันเมื่อเซสชันเงียบครบ 30 นาที ทั้งหมดจะเข้า journal ของคุณ ผลลัพธ์จากเครื่องมือและเซสชันที่ไม่โต้ตอบหรือ SDK จะเว้นไว้ พรอมต์ที่เก่ากว่าข้อความถอดเสียงที่ Claude Code เก็บไว้จะเข้ามาโดยไม่มีคำตอบ
linux.agents.cli.about = จัดการแหล่งข้อมูลเซสชัน Claude Code และ Codex
linux.agents.cli.busyline = กำลังทำงานกับเซสชัน { $agent }…
linux.agents.cli.helpwarning = ใช้เฉพาะกับเซสชันที่คุณพิมพ์ด้วยตัวเองเท่านั้น หลีกเลี่ยงการใช้หากมีเครื่องมืออื่นควบคุมหรือครอบ Claude Code หรือ Codex อยู่ตรงนี้ เพราะข้อมูลป้อนเข้าอัตโนมัติมีลักษณะเหมือนที่คุณพิมพ์
linux.agents.cli.nonefound = ไม่พบบันทึกระบบของเซสชัน Claude Code หรือ Codex ในตำแหน่งปกติ
linux.agents.cli.notdetected = ไม่พบบันทึกระบบของเซสชัน { $agent } ในตำแหน่งปกติ
linux.agents.cli.offabout = ปิดแหล่งข้อมูลเอเจนต์เขียนโค้ด
linux.agents.cli.onabout = เปิดแหล่งข้อมูลเอเจนต์เขียนโค้ด (รวมประวัติที่มีอยู่)
linux.agents.cli.onceabout = นำเข้าประวัติที่มีอยู่ครั้งเดียวโดยไม่เปิดแหล่งข้อมูล
linux.agents.cli.oncestarted = กำลังนำเข้าประวัติ { $agent } ของคุณครั้งเดียว { $agent } จะยังปิดอยู่เมื่อเสร็จ
linux.agents.cli.statusabout = แสดงแหล่งข้อมูลเอเจนต์เขียนโค้ดที่ตรวจพบและสถานะ
linux.agents.cli.statusline = { $agent }: { $state }
linux.agents.cli.turnedoff = ปิด { $agent } แล้ว สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่
linux.agents.cli.turnedon = เปิด { $agent } แล้ว รวมถึงประวัติที่มีอยู่ของคุณ
linux.agents.cli.warning = หมายเหตุ: ใช้เฉพาะกับเซสชันที่คุณพิมพ์ด้วยตัวเองเท่านั้น หลีกเลี่ยงการใช้หากมีเครื่องมืออื่นควบคุมหรือครอบ { $agent } อยู่ตรงนี้ เพราะข้อมูลป้อนเข้าอัตโนมัติมีลักษณะเหมือนที่คุณพิมพ์
linux.agents.codexbreath = แอป solstone รับสิ่งที่คุณพิมพ์ใน Codex พร้อมคำตอบก่อนหน้า และคำตอบสุดท้ายของแต่ละเซสชันเมื่อเซสชันเงียบครบ 30 นาที ทั้งหมดจะเข้า journal ของคุณ ผลลัพธ์จากเครื่องมือและเซสชันที่ไม่โต้ตอบหรือ SDK จะเว้นไว้
linux.agents.importing = กำลังนำเข้าประวัติ…
linux.agents.importingdetail = กำลังนำเข้าประวัติ { $agent } ของคุณ…
linux.agents.importonce = นำเข้าครั้งเดียว
linux.agents.keepon = เปิดไว้ต่อ
linux.agents.paused = พักอยู่ขณะที่แอป solstone พักอยู่
linux.agents.staysinjournal = สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่หากคุณปิดตัวเลือกนี้
linux.agents.trouble = เกิดปัญหากับเซสชัน { $agent } ของคุณ ตรวจสอบว่าอ่านบันทึกระบบของเซสชัน { $agent } ได้ และ journal ของคุณเชื่อมต่อได้และเป็นปัจจุบัน แล้วลองอีกครั้ง
linux.agents.troublesub = ทำไม่เสร็จ
linux.agents.turnoff = ปิด
linux.agents.waiting = { $count ->
   *[other] รอซิงก์ { $display } รายการ
}
linux.copy.noticealerts = การแจ้งเตือนบนคอมพิวเตอร์เครื่องนี้
linux.copy.noticealertsoff = ปิดอยู่ เปิดตัวเลือกนี้เพื่อรับแบนเนอร์เดสก์ท็อปผ่านเดสก์ท็อปเซสชันของคุณ
linux.copy.noticealertson = เปิดอยู่ การแจ้งเตือนใหม่จะแสดงเป็นแบนเนอร์เดสก์ท็อป
linux.copy.noticeapionly = ประวัติการแจ้งเตือนยังไม่พร้อมใน journal ของคุณ อัปเดต journal เพื่อเปิดที่นี่
linux.copy.noticedenied = คอมพิวเตอร์เครื่องนี้เปิดประวัติการแจ้งเตือนไม่ได้
linux.copy.noticeheadless = การติดตั้งแบบบรรทัดคำสั่งที่ไม่มีเดสก์ท็อปจะไม่แสดงแบนเนอร์ ให้เปิดประวัติการแจ้งเตือนใน journal ของคุณแทน
linux.copy.noticehistory = ประวัติการแจ้งเตือน
linux.copy.noticehistorybody = เปิดการแจ้งเตือนที่บันทึกไว้ใน journal ของคุณ
linux.copy.noticehistoryopen = เปิดประวัติการแจ้งเตือน
linux.copy.noticelocked = ปลดล็อก journal ของคุณ แล้วลองเปิดประวัติการแจ้งเตือนอีกครั้ง
linux.copy.noticeportal = เดสก์ท็อป linux บางตัวไม่เปิดแอปเมื่อคุณคลิกแบนเนอร์ หากคลิกแล้วไม่มีอะไรเกิดขึ้น ให้เปิดประวัติการแจ้งเตือนที่นี่
linux.copy.noticesection = การแจ้งเตือน
linux.copy.noticeunavailable = ไม่มีบริการแจ้งเตือนบนเดสก์ท็อปตอบสนองในเซสชันนี้ ประวัติการแจ้งเตือนยังใช้ได้ที่นี่
linux.copy.noticeunsupported = journal ของคุณยังไม่มีประวัติการแจ้งเตือน
linux.glow.close.a11y = ปิด glow
linux.glow.editor.placeholder.a11y = ข้อความที่พิมพ์
linux.glow.guide.desktop.body = ในโหมดเสียง ไมโครโฟนจะเปิดอยู่ และสิ่งที่คุณแชร์จะเข้า journal ของคุณโดยตรง glow ยังช่วยสอนให้ journal รู้จักเสียงของคุณด้วย
linux.glow.guide.desktop.cta = เข้าใจแล้ว
linux.glow.guide.desktop.title = วิธีทำงานของ glow
linux.glow.guide.footer.desktop = การพิมพ์จะปิดเสียงไมโครโฟน การสลับไปแอปอื่น ย่อหน้าต่าง หรือล็อกหน้าจอจะสิ้นสุด glow ด้วย
linux.glow.guide.motion.pause.a11y = พักแอนิเมชัน
linux.glow.guide.motion.play.a11y = เล่นแอนิเมชัน
linux.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W หรือวางเมาส์มุมขวาบน ×
linux.glow.guide.tile.finish.title = เสร็จสิ้น
linux.glow.guide.tile.open.caption.linux = Ctrl+G ในแอป · ถาดระบบหรือการตั้งค่า glow
linux.glow.guide.tile.open.title = เปิด glow
linux.glow.guide.tile.type.caption.desktop = คลิกตรงกลางหรือเริ่มพิมพ์
linux.glow.guide.tile.type.title = พิมพ์แทน
linux.glow.guide.tile.voice.caption.winlinux = คลิกขอบหรือ Ctrl+Shift+M
linux.glow.guide.tile.voice.title = กลับไปใช้เสียง
linux.glow.home.action.hint.desktop = เปิดพื้นที่ส่วนตัวสำหรับพูดหรือพิมพ์ลงใน journal ของคุณ
linux.glow.menu.item = เปิด glow
linux.glow.mode.type.a11y = สลับเป็นโหมดพิมพ์
linux.glow.mode.voice.a11y = สลับเป็นโหมดเสียง
linux.glow.name = glow
linux.glow.settings.guide.button = ดูวิธีทำงานของ glow
linux.glow.settings.inputs.heading = อุปกรณ์รับเข้า
linux.glow.settings.mic.default = ค่าเริ่มต้นของระบบ
linux.glow.settings.mic.label = ไมโครโฟน
linux.glow.settings.mic.listfailed = แสดงรายการไมโครโฟนไม่ได้
linux.glow.settings.mic.none = ไม่พบไมโครโฟน
linux.glow.settings.mic.selectedmissing = ไม่ได้เชื่อมต่อ { $name }
linux.glow.settings.savefailed = บันทึกการตั้งค่า glow ของคุณไม่ได้ ลองอีกครั้งในอีกสักครู่
linux.glow.settings.scene.garden = สวน
linux.glow.settings.scene.heading = ฉาก
linux.glow.settings.scene.stars = ดวงดาว
linux.glow.settings.sensitivity.heading = ความไวต่อเสียง
linux.glow.settings.sensitivity.help = ระดับที่ฉากตอบสนองต่อเสียงเบา
linux.glow.settings.sensitivity.reset = รีเซ็ตเป็น 3x
linux.glow.state.miclost = ตัดการเชื่อมต่อไมโครโฟนแล้ว · สลับเป็นพิมพ์
linux.glow.state.micmissing = ไม่พบไมโครโฟน · พิมพ์เท่านั้น
linux.glow.state.micselectedmissing = ไม่ได้เชื่อมต่อไมโครโฟนที่เลือก · พิมพ์เท่านั้น
linux.glow.state.micunavailable = ใช้ไมโครโฟนไม่ได้ · พิมพ์เท่านั้น
linux.glow.state.notready = glow ยังไม่พร้อมบนอุปกรณ์นี้ ต้องตั้งค่าให้เสร็จจาก journal ของคุณก่อน
linux.glow.state.notready.retry = ลองอีกครั้ง
linux.glow.state.openfailed = ตอนนี้เปิด glow ไม่ได้ ลองอีกครั้งในอีกสักครู่
linux.glow.state.nolock = เปิด glow ไม่ได้ เพราะตรวจสอบการล็อกหน้าจอไม่ได้ ดูรายละเอียด
linux.glow.state.nolock.details = รายละเอียดสำหรับฝ่ายช่วยเหลือ:
linux.glow.state.nolock.explain = glow จะเปิดก็ต่อเมื่อแอปรู้ได้ว่าหน้าจอของคุณล็อกอยู่หรือไม่ เพื่อให้ปิดได้เมื่อคุณล็อกหน้าจอ แอปตรวจไม่พบข้อมูลนี้บนคอมพิวเตอร์เครื่องนี้ ดูความช่วยเหลือได้ที่ { $url }
linux.glow.state.nolock.notice = เปิด glow ไม่ได้ เพราะแอปไม่รู้ว่าหน้าจอของคุณล็อกเมื่อใด เปิดแอป solstone แล้วเลือก glow เพื่อดูรายละเอียด
linux.glow.state.savefailed.generic = บันทึก glow บนอุปกรณ์นี้ไม่ได้ ลองอีกครั้งในอีกสักครู่
linux.glow.state.savefailed.storagefull = บันทึก glow ไม่ได้เพราะพื้นที่จัดเก็บเต็ม เพิ่มพื้นที่ว่างบนอุปกรณ์นี้แล้วลองอีกครั้ง
linux.glow.state.sendconflict = เพิ่ม glow ลงใน journal ของคุณไม่ได้ และ glow ยังอยู่บนอุปกรณ์นี้
linux.health.synchealthwaiting = สถานะการซิงก์: เชื่อมต่อแล้ว รอซิงก์
linux.health.syncwaiting = การซิงก์: เชื่อมต่อแล้ว รอซิงก์
linux.pill.syncinglinger = กำลังซิงก์
linux.pill.waitingunconfirmed = รอซิงก์
linux.screenshots.unreadable = อ่าน { $folder } ไม่ได้
linux.shell.browserroomfull = ตอนนี้ไม่มีพื้นที่ว่างสำหรับหน้าเบราว์เซอร์เพิ่มเติม
linux.shell.screenactivityfailed = บันทึกกิจกรรมบนเดสก์ท็อปไม่ได้
linux.shell.terminalrestarting = การรับข้อมูลเทอร์มินัลทำงานต่อไม่ได้
linux.shell.terminaltmuxmissing = ไม่พบ { $literal1 }
linux.shell.terminalwaitinglegacy = ยังติดตั้ง solstone สำหรับ { $literal1 } อยู่
linux.shell.withactivity = พร้อมกิจกรรม
linux.technical.heldnote = รายการที่พักไว้บนคอมพิวเตอร์เครื่องนี้ส่งหรือดำเนินการให้เสร็จไม่ได้ แอปจะลองส่งรายการที่ถูกปฏิเสธอีกครั้งเอง ลบรายการที่นี่เฉพาะเมื่อไม่ต้องการเก็บไว้แล้ว
linux.technical.removeconfirm = ลบรายการที่พักไว้นี้ออกจากคอมพิวเตอร์เครื่องนี้ไหม? ย้อนกลับไม่ได้
linux.technical.removefailed = ตอนนี้ลบรายการนั้นไม่ได้ ลองอีกครั้งในอีกสักครู่
linux.technical.removing = กำลังลบ…
linux.tile.manage = จัดการในไทล์
linux.tile.moreoptions = ตัวเลือกเพิ่มเติม
linux.tile.notice.busy = เปิดไทล์ไว้ใน journal ของคุณมากเกินไป ปิดไทล์ที่ไม่ได้ใช้ หรือลองอีกครั้งภายหลัง
linux.tile.notice.cantopenhere = เปิดไทล์บนคอมพิวเตอร์เครื่องนี้ไม่ได้
linux.tile.notice.closed = ไทล์นี้ปิดลง เปิดอีกครั้งจากหน้าหลักหากยังอยู่
linux.tile.notice.offline = ตอนนี้เชื่อมต่อกับ journal ของคุณไม่ได้ เชื่อมต่อใหม่เพื่อเปิดไทล์นี้
linux.tile.reload = โหลดใหม่
linux.tile.reloadtile = โหลดไทล์ใหม่
linux.tile.unpin = นำออกจากหน้าหลัก
linux.tray.connectedwaitingunconfirmed = เชื่อมต่อแล้ว · รอซิงก์
linux.tray.connecting = กำลังเชื่อมต่อ…
linux.welcome.alert = เชื่อมต่อกับ journal ของคุณเพื่อรับการแจ้งเตือน
linux.welcome.another = ใช้คอมพิวเตอร์เครื่องอื่น
linux.welcome.begin = มาเริ่มจดจำกัน
linux.welcome.confirm = เมื่อคุณยืนยัน ความทรงจำที่รออยู่จะส่งถึง journal นี้
linux.welcome.connect = เชื่อมต่อกับ journal ของคุณ
linux.welcome.create = สร้าง journal ของคุณ
linux.welcome.demodevices = อุปกรณ์
linux.welcome.demonetwork = เครือข่าย
linux.welcome.demopair = จับคู่อุปกรณ์
linux.welcome.existing = ฉันมี journal อยู่แล้ว
linux.welcome.find = เปิดแดชบอร์ดของ journal ของคุณบนคอมพิวเตอร์ที่ journal ของคุณทำงานอยู่ หรือบนอุปกรณ์ใดก็ได้ที่จับคู่กับ journal ไว้แล้ว บนโทรศัพท์ ให้เริ่มจาก "เพิ่มเติม" ในหน้าเครือข่าย เลื่อนไปที่อุปกรณ์ แล้วเลือก "จับคู่อุปกรณ์"
linux.welcome.here = บนอุปกรณ์นี้
linux.welcome.intro = คุณเริ่มได้เลย ความทรงจำของคุณจะรออยู่บนอุปกรณ์นี้จนกว่าคุณจะเชื่อมต่อกับ journal ของคุณ
linux.welcome.legendbook = ใน journal ของคุณ
linux.welcome.legenddevice = บนอุปกรณ์นี้
linux.welcome.legendplay = เล่นแอนิเมชันอีกครั้ง
linux.welcome.linux = linux
linux.welcome.local = ความทรงจำของคุณจะรออยู่บนอุปกรณ์นี้จนกว่าคุณจะเชื่อมต่อกับ journal ของคุณ
linux.welcome.mac = mac
linux.welcome.range = เชื่อมต่อกับ journal ของคุณก่อน เพื่อจะได้เลือกเพียงครั้งเดียวว่าจะย้อนกลับไปนานแค่ไหน
linux.welcome.save = อุปกรณ์นี้บันทึกตัวเลือกของคุณไม่ได้ ลองอีกครั้ง
linux.welcome.service = เริ่มแอป solstone จากหน้าหลักเพื่อใช้ลิงก์จับคู่
linux.welcome.some = มีความทรงจำบางรายการรออยู่บนอุปกรณ์นี้
linux.welcome.title = ยินดีต้อนรับสู่ solstone
linux.welcome.unknown = อุปกรณ์นี้ยังแสดงจำนวนทั้งหมดไม่ได้
linux.welcome.waiting = { $count ->
   *[other] มีความทรงจำรออยู่ { $formatted } รายการ
}
linux.welcome.where = แสดงให้ดูว่าอยู่ที่ไหน
linux.welcome.windows = windows
linux.window.audioactivityonly = ในส่วนหน้าจอ ให้ปิด "เฉพาะกิจกรรม" บันทึกการตั้งค่า แล้วเริ่มแอปใหม่
linux.window.audiobreath = แอป solstone รับเสียงสำหรับ journal ของคุณ แม้ขณะปิดหน้าจออยู่
linux.window.audioinputs = ไมโครโฟนและเสียงจากคอมพิวเตอร์
linux.window.audiounavailable = ตรวจสอบการตั้งค่าเสียง แล้วปิดและเปิดเสียงอีกครั้ง
linux.window.browserdiscard = ละทิ้งหน้าเบราว์เซอร์ที่รออยู่
linux.window.browserdiscardcommit = ละทิ้งหน้า
linux.window.browserdiscardconfirm = ระบบจะลบหน้าจากเบราว์เซอร์ที่ยังรอเข้า journal ของคุณออกจากคอมพิวเตอร์เครื่องนี้
linux.window.browserdiscarded = ละทิ้งแล้ว
linux.window.browserdiscardfailed = ละทิ้งไม่เสร็จ สิ่งที่เหลือยังอยู่บนคอมพิวเตอร์เครื่องนี้
linux.window.browserroomfull = พื้นที่สำหรับหน้าเบราว์เซอร์บนคอมพิวเตอร์เครื่องนี้เต็มแล้ว จะไม่มีหน้าใหม่เข้ามาจนกว่าหน้าที่รอจะเข้า journal ของคุณหรือคุณจะละทิ้ง
linux.window.screenactivityfailed = บันทึกกิจกรรมบนเดสก์ท็อปบนคอมพิวเตอร์เครื่องนี้ไม่ได้ ตรวจสอบพื้นที่ว่าง แล้วเลือก "ลองอีกครั้ง"
linux.window.screenloginunavailabledetail = ตรวจสอบไม่ได้ว่าเซสชันใดอยู่หน้าจอ ตรวจว่า { $literal1 } ทำงานอยู่ แล้วเลือก "ลองอีกครั้ง"
linux.window.screenunreachabledetail = เชื่อมต่อกับเดสก์ท็อปเซสชันของคุณไม่ได้ เลือก "ลองอีกครั้ง" หรือออกจากระบบแล้วเข้าสู่ระบบใหม่
linux.window.terminalrestarting = การรับข้อมูลเทอร์มินัลทำงานต่อไม่ได้ เลือก "ลองอีกครั้ง"
linux.window.terminaltmuxmissing = ไม่พบ { $literal1 } บนคอมพิวเตอร์เครื่องนี้ ติดตั้ง { $literal1 } แล้วเลือก "ลองอีกครั้ง"
linux.window.terminalwaitinglegacy = ยังติดตั้ง solstone สำหรับ { $literal1 } อยู่ รัน { $literal2 } terminal on ในเทอร์มินัลเพื่อย้ายเข้ามา
linux.window.whatiswaiting = รายการที่รออยู่

linux.addmore.needsjournal = ต้องมี journal
linux.screenshots.missinggeneric = ไม่มีโฟลเดอร์ภาพหน้าจอบนคอมพิวเตอร์เครื่องนี้แล้ว
linux.screenshots.unreadablegeneric = อ่านโฟลเดอร์ภาพหน้าจอไม่ได้
linux.welcome.back = ‹ ย้อนกลับ
linux.welcome.connectsubmit = เชื่อมต่อ
linux.welcome.startingdetail = กำลังเริ่มแอป solstone เพื่อให้คุณวางลิงก์จับคู่ได้

linux.desktop.anothercopyisalreadyrunning = แอป solstone อีกตัวกำลังทำงานอยู่ (ถือครอง { $busname }) จึงไม่ได้เริ่มตัวนี้ หากต้องการตรวจสอบ ให้รันคำสั่ง: { $statuscommand }
linux.doctor.warnfirefoxsnaprefusedaskagain = เตือน{ $ws1 }firefox (snap){ $ws2 }คุณตั้งค่าเดสก์ท็อปไม่ให้ firefox เปิดแอป solstone จึงไม่ได้รับข้อมูลจาก firefox หากต้องการให้ถามอีกครั้ง ให้รัน:{ $ws3 }{ $command }
linux.window.startsatlogin = แอป solstone จะเริ่มทำงานเมื่อคุณลงชื่อเข้าใช้คอมพิวเตอร์เครื่องนี้

linux.cli.cachedays = { $count ->
   *[other] ในช่วง { $count } วัน
    }

linux.cli.cachesegments = { $count ->
   *[other] { $count } ช่วง
    }

linux.cli.cachesummary = { $ws1 }{ $segments } { $days } { $size } MB

linux.cli.incompletesegments = { $count ->
   *[other] { $ws1 }ช่วงที่ยังไม่เสร็จ { $count } ช่วง
    }

linux.cli.startatlogin = เริ่มแอป solstone เมื่อลงชื่อเข้าใช้: on หรือ off

linux.cli.startatloginnotinstalled = แอป solstone ยังไม่ได้ตั้งค่าให้ทำงานบนคอมพิวเตอร์เครื่องนี้ { $literal1 } จะเริ่มแอปตอนนี้และเมื่อคุณลงชื่อเข้าใช้

linux.copy.notesprogress = { $count ->
   *[other] โน้ต { $sent } จาก { $found } รายการอยู่ใน journal ของคุณ
    }

linux.copy.screenshotsprogress = { $count ->
   *[other] ภาพหน้าจอ { $done } จาก { $total } ภาพอยู่ใน journal ของคุณ
    }

linux.copy.thisstartsthesolstoneappnow = นี่จะเริ่มแอป solstone ทันที การเปิดหน้าต่างนี้เพียงอย่างเดียวจะไม่เริ่มการรับข้อมูล

linux.doctor.failedcount = { $count ->
   *[other] ไม่ผ่าน { $count } รายการ
    }

linux.doctor.gstreamerelements = { $count ->
   *[other] ไม่พบองค์ประกอบ { $literal1 } ชื่อ { $elements } ติดตั้งแพ็กเกจปลั๊กอิน { $literal2 } และ good/base
    }

linux.doctor.summary = { $ws1 }doctor: ตรวจ 10 รายการ { $failed } { $warnings }

linux.doctor.warningcount = { $count ->
   *[other] คำเตือน { $count } รายการ
    }

linux.folders.estdays = { $count ->
   *[other] { $display } วัน
    }

linux.folders.estsegments = { $count ->
   *[other] ~{ $display } ช่วง
    }

linux.folders.estthoughts = { $count ->
   *[other] ~{ $display } งานคิด
    }

linux.folders.oncount = { $count ->
   *[other] เปิดอยู่ { $count } โฟลเดอร์
    }

linux.folders.pageprogresscount = { $count ->
   *[other] { $done } จาก { $total } รายการอยู่ใน journal ของคุณ
    }

linux.folders.pausedcount = { $count ->
   *[other] พักอยู่ { $count } โฟลเดอร์
    }

linux.folders.previewcontentcount = { $count ->
   *[other] ไฟล์ที่มีเนื้อหา { $display } ไฟล์ ({ $size })
    }

linux.folders.previewmetacount = { $count ->
   *[other] ไฟล์อื่น { $display } ไฟล์ (เฉพาะรายละเอียด)
    }

linux.folders.previewspancount = { $count ->
   *[other] { $display } รายการ · { $start } ถึง { $end }
    }

linux.folders.tileprogresscount = { $count ->
   *[other] { $folder } · { $display } จาก { $total } รายการอยู่ใน journal ของคุณ
    }

linux.home.allpausedcount = { $count ->
   *[other] พักอยู่ ({ $display })
    }

linux.home.allrunningcount = { $count ->
   *[other] ทำงานเงียบ ๆ ({ $display })
    }

linux.home.pausedcount = { $count ->
   *[other] พักอยู่ { $display } แหล่ง
    }

linux.home.runningcount = { $count ->
   *[other] ทำงานเงียบ ๆ { $display } แหล่ง
    }

linux.home.runningpausedpair = { $running } · { $paused }

linux.import.filecount = { $count ->
   *[other] { $count } ไฟล์
    }

linux.import.progressqueued = { $count ->
   *[other] { $sent } จาก { $total } · รออีก { $count } ไฟล์
    }

linux.import.readyinjournalcount = { $count ->
   *[other] พร้อมใน journal ของคุณ { $count } รายการ
    }

linux.import.reviewcount = { $count ->
   *[other] พร้อมให้ตรวจทาน { $count } รายการ
    }

linux.import.waitingcount = { $count ->
   *[other] รอส่ง { $count } ไฟล์
    }

linux.panel.pausedforminutes = { $count ->
   *[other] พักเป็นเวลา { $count } นาที รัน { $literal1 } resume เพื่อจบการพักก่อนกำหนด
    }

linux.pill.syncingcount = { $count ->
   *[other] กำลังซิงก์ { $count } รายการ
    }

linux.pill.waitingcount = { $count ->
   *[other] รออยู่ { $count } รายการ
    }

linux.service.loginstartunchanged = เปลี่ยนการเริ่มเมื่อลงชื่อเข้าใช้ไม่ได้

linux.shell.pauseminutesleft = { $count ->
   *[other] พักอยู่ เหลือ { $count } นาที
    }

linux.status.heldoldestdays = { $count ->
   *[other] เก่าสุด { $count } วัน
    }

linux.status.heldsegments = { $count ->
   *[other] เก็บไว้: ไม่ได้ส่ง { $count } ช่วง
    }

linux.status.heldsummary = { $held } { $oldest }

linux.terminal.control.oldsegmentsheldcount = { $count ->
   *[other] { $ws1 }ช่วงเก่าที่เก็บไว้ { $count } ช่วง
    }

linux.terminal.control.segmentsheldcount = { $count ->
   *[other] { $ws1 }เก็บไว้ { $count } ช่วง
    }

linux.terminal.control.segmentsunfinishedcount = { $count ->
   *[other] { $ws1 }ช่วงที่ยังไม่เสร็จ { $count } ช่วง รอเทอร์มินัลทำงานอีกครั้ง
    }

linux.terminal.control.segmentswaitingcount = { $count ->
   *[other] { $ws1 }รออัปโหลด { $count } ช่วง
    }

linux.terminal.control.tmuxsegmentscount = { $count ->
   *[other] { $ws1 }ช่วงจาก solstone สำหรับ { $literal2 } รออัปโหลด { $count } ช่วง
    }

linux.tray.connectedwaitingcount = { $count ->
   *[other] เชื่อมต่อแล้ว · รออยู่ { $count } รายการ
    }

linux.tray.offlinewaitingcount = { $count ->
   *[other] ออฟไลน์ · รออยู่ { $count } รายการ
    }

linux.window.startatlogin = เริ่มเมื่อลงชื่อเข้าใช้

linux.window.wontstartatlogin = แอป solstone จะไม่เริ่มเมื่อคุณลงชื่อเข้าใช้คอมพิวเตอร์เครื่องนี้ ขณะที่แอปไม่ได้ทำงานอยู่ แอปจะไม่รับข้อมูลใด ๆ รวมถึงเทอร์มินัล

linux.folders.overlapfact.folder = ทับซ้อนกับโฟลเดอร์ { $name } ของคุณ

linux.folders.overlapfact.obsidian = ทับซ้อนกับ Obsidian vault ({ $name }) ของคุณ

linux.folders.overlapfact.screenshots = ทับซ้อนกับโฟลเดอร์ภาพหน้าจอ ({ $name }) ของคุณ

linux.folders.overlapheading.folder = โฟลเดอร์นี้ทับซ้อนกับโฟลเดอร์ { $name } ของคุณ

linux.folders.overlapheading.obsidian = โฟลเดอร์นี้ทับซ้อนกับ Obsidian vault ({ $name }) ของคุณ

linux.folders.overlapheading.screenshots = โฟลเดอร์นี้ทับซ้อนกับโฟลเดอร์ภาพหน้าจอ ({ $name }) ของคุณ

linux.state.terminalrunning = กำลังทำงาน

linux.terminal.control.couldntusefolder = { $ws1 }ใช้ { $folder } ไม่ได้: อ่านบางอย่างข้างในไม่สำเร็จ

linux.terminal.control.finishing = กำลังดำเนินการขั้นสุดท้าย

linux.terminal.control.newterminalhistory = { $ws1 }จะรับประวัติเทอร์มินัลใหม่จากนี้ และสิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่

linux.terminal.reason.differentjournal = แอปเดิมใช้ journal คนละตัว

linux.terminal.reason.forbidden = journal ไม่อนุญาต

linux.terminal.reason.httpstatus = journal ส่งข้อผิดพลาดกลับมา

linux.terminal.reason.journaltooold = เวอร์ชัน journal เก่าเกินไป

linux.terminal.reason.journalunreachable = เชื่อมต่อกับ journal ไม่ได้

linux.terminal.reason.nooldpairing = ไม่พบการจับคู่เดิม

linux.terminal.reason.operationconflict = คำขอสองรายการขัดกัน

linux.terminal.reason.other = จะลองอีกครั้ง

linux.terminal.reason.paireddevicenotfound = ไม่พบการจับคู่เดิม

linux.terminal.reason.protocolunsupported = journal ต้องอัปเดตก่อน

linux.terminal.reason.replayforbidden = คำขอนั้นใช้ไปแล้ว

linux.terminal.reason.requestinvalid = คำขอไม่ได้รับการยอมรับ

linux.terminal.reason.selfreplacement = แอปเดิมใช้การจับคู่เดียวกัน

linux.terminal.reason.targetconflict = การจับคู่เดิมถูกแทนที่แล้ว

linux.terminal.reason.twooldpairings = พบการจับคู่เดิมมากกว่า 1 รายการ

linux.terminal.state.stoppedbyitself = ตัวประมวลผลหยุดไปเอง

linux.terminal.takeover.stillrunning = solstone สำหรับ { $literal1 } ยังทำงานอยู่

linux.terminal.takeover.stillstopping = solstone สำหรับ { $literal1 } ยังกำลังหยุดอยู่

linux.terminal.takeover.wouldnotstop = solstone สำหรับ { $literal1 } ไม่ยอมหยุด

linux.copy.markunavailablesecond = ใช้งานไม่ได้

linux.window.available = พร้อมใช้งาน

linux.service.keepsrunningafterlogout = แอป solstone จะยังทำงานต่อหลังคุณลงชื่อออก และจะเริ่มทำงานเมื่อเปิดคอมพิวเตอร์เครื่องนี้ เพื่อการนั้น แอปจึงเปิด lingering สำหรับบัญชีของคุณ บริการเบื้องหลังอื่น ๆ จึงทำงานต่อด้วย หากต้องการปิด lingering ให้รัน { $literal1 }

linux.service.stopsafterlogout = แอป solstone จะหยุดทำงานเมื่อคุณลงชื่อออกจากคอมพิวเตอร์เครื่องนี้ และหลังรีสตาร์ตจะยังไม่ทำงานจนกว่าคุณจะลงชื่อเข้าใช้ หากต้องการให้ทำงานต่อ ให้รัน { $literal1 }

linux.window.exitfullscreen = ออกจากโหมดเต็มหน้าจอ

linux.technical.delete = ลบ

linux.shell.lateafternoon = สวัสดีตอนบ่าย

linux.doctor.label.windows = หน้าต่างแอป

linux.doctor.windows.ok = การตรวจสอบสำหรับ glow ไทล์ และหน้าต่าง journal ผ่านแล้ว

linux.doctor.windows.other = doctor ระบุไม่ได้ว่าจะเปิด glow ไทล์ และหน้าต่าง journal ได้หรือไม่ ดูความช่วยเหลือได้ที่ { $url }

linux.doctor.windows.otherjournal = doctor ระบุไม่ได้ว่าจะเปิดหน้าต่าง journal ได้หรือไม่ ดูความช่วยเหลือได้ที่ { $url }

linux.doctor.windows.othertiles = doctor ระบุไม่ได้ว่าจะเปิด glow และไทล์ได้หรือไม่ ดูความช่วยเหลือได้ที่ { $url }

linux.glow.state.cantopenhere = ยังเปิด glow บนคอมพิวเตอร์เครื่องนี้ไม่ได้ ดูวิธีแก้ไข

linux.pill.refusedwaitingcount = { $count ->
   *[other] จับคู่อีกครั้ง · รออยู่ { $count } รายการ
}

linux.service.loginstartunchangeddetail = เปลี่ยนการเริ่มเมื่อลงชื่อเข้าใช้ไม่ได้: { $error } ตรวจสอบด้วย { $literal1 } หรือไปที่ { $literal2 }

linux.terminal.control.couldntusefoldererror = { $ws1 }ใช้ { $folder } ไม่ได้: { $error } (รายละเอียดอยู่ใน { $record } วิธีใช้: { $literal1 })

linux.terminal.reason.httpstatuscode = journal ส่งกลับข้อผิดพลาด { $code }

linux.terminal.reason.unknowncode = ไม่ทราบเหตุผล ({ $code })

linux.welcome.saveretrying = อุปกรณ์นี้ยังบันทึกตัวเลือกของคุณไม่ได้ ระหว่างที่แอป solstone ทำงาน ตัวเลือกนี้ยังมีผล และแอปกำลังลองบันทึกต่อเรื่อย ๆ

linux.window.keptpartial = { $size } (บางส่วน)

linux.windows.blocked = แอปเริ่มแซนด์บ็อกซ์ที่แยกเนื้อหาเว็บออกจากส่วนอื่นของแอปไม่ได้ ในแอป solstone ให้เปิด "journal ของคุณ" แล้วเลือก "ตรวจสอบสถานะ" เพื่อดูตัวเลือก

linux.windows.cantopen = ตอนนี้เปิดหน้าต่าง journal และ glow และไทล์ไม่ได้

linux.windows.fix = วิธีแก้ไข ให้รันคำสั่งนี้ในเทอร์มินัล:

linux.windows.glowandtiles = ตอนนี้เปิด glow และไทล์ไม่ได้

linux.windows.journalonly = ตอนนี้เปิด journal ของคุณในหน้าต่างแยกของตัวเองไม่ได้

linux.windows.missing = สิ่งที่ขาดไปจากคอมพิวเตอร์เครื่องนี้: { $names }

linux.windows.notice = ตอนนี้เปิด glow และไทล์ไม่ได้ เปิด "journal ของคุณ" ในแอป solstone หรือรัน { $command } ในเทอร์มินัลเพื่อดูรายละเอียด

linux.windows.unknownpackage = วิธีแก้ไข ให้ใช้ตัวจัดการแพ็กเกจติดตั้งแพ็กเกจที่มีไฟล์ที่ขาดไป

linux.cli.autofailed = แอปยืนยันการตั้งค่าการอัปเดตอัตโนมัติไม่ได้ ลงชื่อเข้าใช้เดสก์ท็อปของคุณแล้วรัน solstone-linux update --automatic status ดูความช่วยเหลือได้ที่ support.solstone.app

linux.cli.autoinactive = การอัปเดตอัตโนมัติเปิดอยู่ แต่ยังไม่ได้กำหนดเวลาการตรวจสอบรายวัน หากต้องการตั้งค่าอีกครั้ง ให้รัน solstone-linux update --automatic on ในเทอร์มินัล

linux.cli.automatic = ตรวจสอบหรือเปลี่ยนการอัปเดตอัตโนมัติสำหรับแอปที่ติดตั้งแยกต่างหาก

linux.cli.autooff = การอัปเดตอัตโนมัติปิดอยู่ หากต้องการเปิด ให้รัน solstone-linux update --automatic on ในเทอร์มินัล

linux.cli.autoon = การอัปเดตอัตโนมัติเปิดอยู่ แอปจะตรวจสอบวันละครั้ง หากต้องการปิด ให้รัน solstone-linux update --automatic off ในเทอร์มินัล

linux.cli.autopaused = การอัปเดตอัตโนมัติหยุดชั่วคราวหลังลองไม่สำเร็จ 2 ครั้ง หากต้องการให้ตรวจสอบรายวันต่อ ให้รัน solstone-linux update --automatic on ในเทอร์มินัล

linux.cli.autounavailable = คำสั่งนี้ใช้ได้เมื่อตัวติดตั้ง solstone ตั้งค่าเฉพาะแอปในโฟลเดอร์หลักของคุณ หากตั้งค่า journal ของคุณด้วย ให้รัน solstone update --automatic status

linux.windows.approve = ขออนุมัติ

linux.windows.cancelled = ยกเลิกการตั้งค่าแล้ว คุณลองอีกครั้งที่นี่ได้ภายหลัง

linux.windows.checking = กำลังตรวจสอบหน้าต่าง…

linux.windows.damaged = แอปยืนยันไฟล์ตั้งค่าไม่ได้ อัปเดตแอป solstone แล้วลองอีกครั้ง ดูความช่วยเหลือได้ที่ support.solstone.app

linux.windows.failed = แอปตั้งค่าไม่เสร็จ เลือก "ตรวจสอบสถานะ" เพื่อลองอีกครั้ง ดูความช่วยเหลือได้ที่ support.solstone.app

linux.windows.incomplete = การตั้งค่าสำหรับการเข้าสู่ระบบ linux ของคุณยังไม่เสร็จ เลือก "ตรวจสอบสถานะ" เพื่อลองอีกครั้ง

linux.windows.inlineall = ตอนนี้เปิดหน้าต่าง journal และ glow และไทล์ไม่ได้

linux.windows.inlinejournal = ตอนนี้เปิด journal ของคุณในหน้าต่างแยกของตัวเองไม่ได้

linux.windows.missingtools = คอมพิวเตอร์เครื่องนี้ขาดสิ่งที่แอปต้องใช้ในการตั้งค่า ขอความช่วยเหลือจากผู้ดูแลระบบ ดูรายละเอียดได้ที่ support.solstone.app

linux.windows.newer = คอมพิวเตอร์เครื่องนี้มีบริการหน้าต่างเวอร์ชันใหม่กว่า อัปเดตแอป solstone แล้วเลือก "ตรวจสอบสถานะ"

linux.windows.noadmin = linux ขออนุมัติไม่ได้ ขอความช่วยเหลือจากผู้ดูแลระบบ แล้วลองอีกครั้งที่นี่

linux.windows.offer = คอมพิวเตอร์เครื่องนี้ต้องได้รับสิทธิ์เพื่อแยกเนื้อหาเว็บออกจากส่วนอื่นของแอป คุณยังใช้แอปต่อและเปิด journal ของคุณในเบราว์เซอร์ได้

linux.windows.options = ตั้งค่าหน้าต่าง

linux.windows.pending = กำลังรอให้ linux ตั้งค่าเสร็จ…

linux.windows.permission = ผู้ดูแลระบบอนุญาตให้แอปเปิดหน้าต่างเหล่านี้ได้อย่างปลอดภัยสำหรับการเข้าสู่ระบบ linux ของคุณได้ linux จะขออนุมัติเพื่อรัน dpkg โดยจะติดตั้งบริการระบบที่ตรวจสอบไฟล์แอปที่ลงนามแล้วเมื่อหน้าต่างต้องใช้

linux.windows.ready = หน้าต่างผ่านการตรวจสอบแล้ว เลือก "เปิด journal ของคุณ" หรือลองเปิด glow หรือไทล์ของคุณอีกครั้ง

linux.windows.remove = ผู้ดูแลระบบนำ solstone-window-service ออกได้ การทำเช่นนี้จะปิดหน้าต่างที่ใช้บริการนี้สำหรับทุกคนบนคอมพิวเตอร์เครื่องนี้

linux.windows.servicefailed = บริการที่เปิดหน้าต่างเหล่านี้ไม่ผ่านการตรวจสอบ เลือก "ตรวจสอบสถานะ" เพื่อลองอีกครั้ง ดูความช่วยเหลือได้ที่ support.solstone.app

linux.windows.unavailable = ตอนนี้แอปตั้งค่าหน้าต่างเหล่านี้บนคอมพิวเตอร์เครื่องนี้ไม่ได้ คุณยังใช้ journal ของคุณในเบราว์เซอร์ได้ ดูความช่วยเหลือได้ที่ support.solstone.app

linux.windows.updates = แอปของคุณยังอยู่ในโฟลเดอร์หลัก การอัปเดตทั่วไปจะไม่ถามอีก

linux.windows.waiting = กำลังตรวจสอบสิ่งที่หน้าต่างเหล่านี้ต้องใช้…

linux.folders.software.confirmaction = นำเข้าแพ็กเกจเหล่านี้

linux.folders.software.confirmbody = ไฟล์ใดก็ตามข้างในที่ตรงกับประเภทไฟล์และช่วงเวลาที่คุณเลือกจะเข้า journal ของคุณ ซึ่งอาจมีหลายพันไฟล์ และไฟล์เหล่านั้นจะยังอยู่หากคุณปิดตัวเลือกนี้ภายหลัง

linux.folders.software.confirmtitle = นำเข้าแพ็กเกจซอฟต์แวร์ไหม?

linux.folders.software.heading = แพ็กเกจซอฟต์แวร์

linux.folders.software.leftout = แพ็กเกจซอฟต์แวร์ที่เว้นไว้

linux.folders.software.offnote = ชุดเครื่องมือ ไลบรารีโค้ด และผลลัพธ์จากการบิลด์มักไม่ใช่งานของคุณเอง จึงจะเว้นไว้หากคุณไม่เปิดตัวเลือกนี้

linux.folders.software.onnote = ชุดเครื่องมือ ไลบรารีโค้ด และผลลัพธ์จากการบิลด์จะเข้ามาด้วย แต่เฉพาะที่ตรงกับประเภทไฟล์และช่วงเวลาที่คุณเลือก

linux.folders.software.showall = แสดงทั้งหมด { $count } รายการ

linux.folders.software.staysnote = สิ่งที่อยู่ใน journal ของคุณแล้วจะยังอยู่

linux.folders.software.toggle = นำเข้าแพ็กเกจซอฟต์แวร์

linux.home.screenlockunseen = แอปไม่ทราบว่าหน้าจอล็อกอยู่เมื่อใด ดังนั้นการล็อกหน้าจอจึงไม่หยุดการรับข้อมูลจากหน้าจอ จากกิจกรรมบนเดสก์ท็อป หรือจากเบราว์เซอร์

linux.local.home = มอบบ้านให้ความทรงจำของคุณ

linux.local.homeconnected = เชื่อมต่อ journal ของคุณแล้ว

linux.local.homefilling = ความทรงจำของคุณกำลังเข้าสู่ journal

linux.local.homeinvite = เปิดแหล่งข้อมูลได้ทุกเมื่อ ข้อมูลที่เข้ามาจะรออยู่บนอุปกรณ์นี้จนกว่าคุณจะเชื่อมต่อกับ journal ของคุณ

linux.local.homeleft = { $count ->
       *[other] ยังรอเข้า journal อีก { $formatted } รายการ
    }

linux.local.homewaiting = { $count ->
       *[other] ความทรงจำ { $formatted } รายการกำลังรอ journal ของคุณ
    }

linux.local.homewaitingline = เมื่อเชื่อมต่อกับ journal ของคุณแล้ว ข้อมูลที่รออยู่จะเข้าสู่ journal

linux.window.takeoutphotos.setupabove = เชื่อมต่อกับ journal ของคุณใต้ "ค้นหาไฟล์ส่งออก" ด้านบนเพื่อสแกนรูปภาพจาก Google Takeout

linux.window.terminalbreath = แอป solstone รับเฉพาะเซสชัน { $literal1 } ของคุณบนคอมพิวเตอร์เครื่องนี้ รวมถึงเซสชันเหล่านั้นที่คุณใช้ผ่าน { $literal2 } ทุกอย่างที่แอปได้รับจากเซสชันเหล่านั้นจะเข้าสู่ journal ของคุณ

linux.window.nothingwaitingtosync = ไม่มีรายการรอซิงก์
