linux.about.ageday = { $count ->
   *[other] { $formatted } hari yang lalu
}

linux.about.agehour = { $count ->
   *[other] { $formatted } jam yang lalu
}

linux.about.ageminute = { $count ->
   *[other] { $formatted } menit yang lalu
}

linux.about.app = aplikasi desktop linux

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = jurnal

linux.about.lastseen = { $journal } · terakhir terlihat { $age }

linux.about.now = baru saja

linux.about.unknown = versi jurnal tidak diketahui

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

linux.addmore.browseall = jelajahi semua pengimpor di jurnal Anda

linux.addmore.browsealldesc = aplikasi catatan harian, blog, obrolan AI, catatan, dan data tubuh

linux.addmore.checkingstatusnote = memeriksa status…

linux.addmore.choosefiles = pilih file di komputer ini

linux.addmore.choosefilesdesc = PDF, audio, gambar, atau ekspor aplikasi

linux.addmore.devicesunavailable = tidak dapat memuat perangkat Anda lainnya yang menggunakan sumber ini saat ini.

linux.addmore.empty = tidak ada yang cocok dengan "{ $query }".

linux.addmore.guide = panduan

linux.addmore.includesfamily = mencakup { $member }

linux.addmore.loadingnote = memeriksa jurnal Anda…

linux.addmore.localbrowsersdesc = halaman di situs yang Anda izinkan di browser Anda

linux.addmore.localclaudecodedesc = apa yang Anda ketik di Claude Code, balasan sebelumnya, dan balasan terakhir setiap sesi

linux.addmore.localcodexdesc = apa yang Anda ketik di Codex, balasan sebelumnya, dan balasan terakhir setiap sesi

linux.addmore.localfoldersdesc = catatan, dokumen, dan gambar dari folder yang dipilih

linux.addmore.localobsidiandesc = catatan Markdown dari vault lokal

linux.addmore.localscreendesc = layar dan aktivitas desktop Anda

linux.addmore.localscreenshotsdesc = tangkapan layar yang disimpan di komputer ini

linux.addmore.localterminaldesc = sesi tmux di komputer ini

linux.addmore.needsjournal = perlu jurnal

linux.addmore.offlinenote = tidak dapat terhubung ke jurnal Anda saat ini. sumber di komputer ini dan impor file tetap berfungsi.

linux.addmore.openfailed = tidak dapat membuka jurnal Anda saat ini. coba lagi.

linux.addmore.openimports = buka impor di jurnal Anda

linux.addmore.opensources = buka sumber di jurnal Anda

linux.addmore.refusednote = jurnal Anda berhenti menerima komputer ini. pasangkan komputer ini lagi untuk melihat sumber yang terhubung ke sana, pengimpor aplikasi, dan sumber untuk perangkat Anda lainnya.

linux.addmore.searcharia = cari sumber, aplikasi, dan impor

linux.addmore.searchplaceholder = cari sumber, aplikasi, atau ekspor

linux.addmore.sectionimports = impor file atau dari aplikasi lain

linux.addmore.sectionlocal = di komputer ini

linux.addmore.sectionlocalactive = sudah aktif

linux.addmore.sectionotherdevices = tersedia di perangkat Anda yang lain

linux.addmore.sectionsyncs = hubungkan ke jurnal Anda

linux.addmore.servicedownnote = aplikasi solstone tidak berjalan atau tidak menjawab saat ini.

linux.addmore.setup = siapkan

linux.addmore.unpairednote = hubungkan jurnal untuk melihat sumber yang terhubung ke sana, pengimpor aplikasi, dan sumber untuk perangkat Anda lainnya.

linux.addmore.unsupportednote = perbarui jurnal Anda untuk menjelajahi sumber dan pengimpor jurnal di sini.

linux.addmore.usedon = digunakan di { $devices }

linux.agents.automationwarning = gunakan ini hanya untuk sesi tempat Anda mengetik sendiri. hindari jika alat lain mengendalikan atau membungkus { $agent } di sini, karena input otomatis terlihat sama seperti input Anda.

linux.agents.checking = memeriksa sesi…

linux.agents.checkingdetail = memeriksa sesi { $agent } Anda…

linux.agents.choicehelper = dengan "biarkan aktif", riwayat yang sudah ada masuk ke jurnal Anda dan sumber tetap aktif untuk sesi baru. dengan "impor sekali", Anda memasukkan riwayat yang sudah ada sekali dan sumber tetap nonaktif.

linux.agents.claudecodebreath = aplikasi solstone menerima apa yang Anda ketik di Claude Code beserta balasan sebelumnya, dan balasan terakhir setiap sesi setelah tidak ada aktivitas di sesi itu selama 30 menit. semuanya masuk ke jurnal Anda. output alat serta sesi non-interaktif atau SDK tidak disertakan. prompt yang lebih lama daripada transkrip yang disimpan Claude Code masuk tanpa balasan.

linux.agents.cli.about = kelola sumber sesi Claude Code dan Codex

linux.agents.cli.busyline = memproses sesi { $agent }…

linux.agents.cli.helpwarning = gunakan ini hanya untuk sesi tempat Anda mengetik sendiri. hindari jika alat lain mengendalikan atau membungkus Claude Code atau Codex di sini, karena input otomatis terlihat sama seperti input Anda.

linux.agents.cli.nonefound = tidak ada log sesi Claude Code atau Codex yang ditemukan di tempat biasanya.

linux.agents.cli.notdetected = tidak ada log sesi { $agent } yang ditemukan di tempat biasanya.

linux.agents.cli.offabout = nonaktifkan sumber agen pemrograman

linux.agents.cli.onabout = aktifkan sumber agen pemrograman (termasuk riwayat yang ada)

linux.agents.cli.onceabout = impor riwayat yang ada sekali tanpa mengaktifkan sumber

linux.agents.cli.oncestarted = mengimpor riwayat { $agent } Anda sekali. { $agent } tetap nonaktif saat selesai.

linux.agents.cli.statusabout = tampilkan sumber agen pemrograman yang terdeteksi dan statusnya

linux.agents.cli.statusline = { $agent }: { $state }

linux.agents.cli.turnedoff = { $agent } nonaktif. yang sudah ada di jurnal Anda tetap ada.

linux.agents.cli.turnedon = { $agent } aktif, termasuk riwayat yang ada.

linux.agents.cli.warning = catatan: gunakan ini hanya untuk sesi tempat Anda mengetik sendiri. hindari jika alat lain mengendalikan atau membungkus { $agent } di sini, karena input otomatis terlihat sama seperti input Anda.

linux.agents.codexbreath = aplikasi solstone menerima apa yang Anda ketik di Codex beserta balasan sebelumnya, dan balasan terakhir setiap sesi setelah tidak ada aktivitas di sesi itu selama 30 menit. semuanya masuk ke jurnal Anda. output alat serta sesi non-interaktif atau SDK tidak disertakan.

linux.agents.importing = mengimpor riwayat…

linux.agents.importingdetail = mengimpor riwayat { $agent } Anda…

linux.agents.importonce = impor sekali

linux.agents.keepon = biarkan aktif

linux.agents.paused = dijeda selama aplikasi solstone dijeda.

linux.agents.staysinjournal = yang sudah ada di jurnal Anda tetap ada jika Anda menonaktifkan ini.

linux.agents.trouble = ada masalah dengan sesi { $agent } Anda. pastikan log sesi { $agent } Anda dapat dibaca serta jurnal Anda dapat dijangkau dan terkini, lalu coba lagi.

linux.agents.troublesub = tidak dapat selesai

linux.agents.turnoff = nonaktifkan

linux.agents.waiting = { $count ->
   *[other] { $display } menunggu sinkronisasi
}

linux.bin.solstoneterminal.couldnotinstallsiginthandler = tidak dapat menginstal handler { $literal1 }: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = tidak dapat menginstal handler { $literal1 }: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: file executable harus menggunakan jalur absolut

linux.bin.solstoneterminal.nothinghere = { $value1 }: tidak ada apa-apa di sini

linux.bin.solstoneterminal.stillrunning = { $value1 }: masih berjalan

linux.browser.status.browserconnected = browser: { $value1 } terhubung

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }halaman browser sebesar { $value1 } di komputer ini, menunggu masuk ke jurnal Anda

linux.browser.status.chromeedge = Chrome atau Edge

linux.browser.status.ifyouhaventyet = { $ws1 }jika Anda belum melakukannya, tambahkan ekstensi solstone ke { $served }: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.clipboard.agentinstructions = aplikasi solstone untuk linux (repo: { $repo })
    Sumber: { $repository }
    Baca INSTALL.md di { $install } untuk penyiapan dan arsitektur.
    Konfigurasi: { $config_path }
    Segmen: { $captures_dir }
    Log: { $logs }
    Layanan: { $service }

linux.control.screenandaudioneedyourdesktopsession = layar dan audio: memerlukan sesi desktop Anda, dan tidak ada yang berjalan

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }solstone for { $literal2 } sudah dihentikan, jadi terminal tetap nonaktif

linux.control.terminalhistorycontinued = { $ws1 }riwayat terminal: dilanjutkan

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }riwayat terminal: dilanjutkan, dengan pemasangan lama

linux.control.thesolstoneappdidnotanswerin = aplikasi solstone tidak merespons tepat waktu; coba lagi sebentar lagi.

linux.control.thesolstoneappisntrunning = { $ws1 }aplikasi solstone tidak berjalan

linux.control.thesolstoneappisntrunningstart = aplikasi solstone tidak berjalan; mulai aplikasi lalu coba lagi.

linux.control.thesolstoneappisstartingtryagain = aplikasi solstone sedang dimulai; coba lagi sebentar lagi

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }perlu perhatian: silakan hubungi dukungan

linux.copy.aboutheading = tentang solstone

linux.copy.aboutmadeby = dibuat oleh { $literal1 }.

linux.copy.activityonly = aktivitas saja

linux.copy.activityroute = rute aktivitas

linux.copy.anythingwaitingsyncstaysthis = apa pun yang menunggu sinkronisasi tetap berada di komputer ini. untuk melihat langkah selanjutnya, jalankan: { $literal1 }

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = apa pun yang menunggu sinkronisasi tetap berada di komputer ini. aplikasi solstone akan mencoba lagi saat jurnal Anda dapat dijangkau.

linux.copy.appsleftoutofdesktopactivity = aplikasi yang tidak disertakan dalam aktivitas desktop

linux.copy.appversion = versi aplikasi

linux.copy.attentioncount = { $count ->
   *[other] { $formatted } perlu perhatian
}

linux.copy.audio = audio

linux.copy.audiointakecancontinue = penerimaan audio dapat berlanjut.

linux.copy.availablelogsareshownbelowcheckthenotesforg = log yang tersedia ditampilkan di bawah. periksa catatan untuk melihat bagian yang kosong sebelum menyimpan salinan.

linux.copy.cancelpairing = batalkan pemasangan

linux.copy.checkingstatus = memeriksa status…

linux.copy.checkstatus = periksa status

linux.copy.choose = pilih

linux.copy.choosefolder = pilih folder

linux.copy.choosefolder.v4cba918b = pilih folder…

linux.copy.chooseobsidianvault = pilih vault { $literal1 } Anda

linux.copy.configfile = file konfigurasi

linux.copy.confirming = mengonfirmasi…

linux.copy.confirmyourjournalsmark = konfirmasi tanda jurnal Anda

linux.copy.connected = terhubung ke

linux.copy.connecting = menghubungkan…

linux.copy.connectjournal = hubungkan ke jurnal Anda

linux.copy.copysaved = salinan disimpan.

linux.copy.couldntcheckwhetherallyoursettingsweresaved = tidak dapat memeriksa apakah semua pengaturan Anda tersimpan. baca ulang pengaturan sebelum mencoba lagi.

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = tidak dapat memeriksa apakah penerimaan dijeda. periksa status sebelum mencoba lagi.

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = tidak dapat memeriksa apakah penerimaan dilanjutkan. periksa status sebelum mencoba lagi.

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = tidak dapat memeriksa apakah pemasangan selesai. periksa status sebelum mencoba lagi.

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = tidak dapat membuka tautan itu. kunjungi { $literal1 } atau kirim email ke { $literal2 }.

linux.copy.couldntopenthesolstonewindow = tidak dapat membuka jendela solstone

linux.copy.couldntopenthesolstonewindowopenxfordetails = tidak dapat membuka jendela solstone. buka { $path } untuk detail.

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = tidak dapat membuka browser Anda. coba lagi, atau buka jurnal Anda dari alamat biasanya.

linux.copy.couldntpauseintaketryagain = tidak dapat menjeda penerimaan. coba lagi.

linux.copy.couldntreadthelogfilestryagain = tidak dapat membaca file log. coba lagi.

linux.copy.couldntreadthelogstryagain = tidak dapat membaca log. coba lagi.

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = tidak dapat membaca status aplikasi solstone. periksa apakah aplikasi berjalan, lalu coba lagi.

linux.copy.couldntreadyoursettingstryagainbeforemaking = tidak dapat membaca pengaturan Anda. coba lagi sebelum membuat perubahan.

linux.copy.couldntrestartthesolstoneappcheckthedetails = tidak dapat memulai ulang aplikasi solstone. periksa detailnya, lalu coba lagi.

linux.copy.couldntresumeintaketryagain = tidak dapat melanjutkan penerimaan. coba lagi.

linux.copy.couldntsaveactivityintaketryagain = tidak dapat menyimpan penerimaan aktivitas. coba lagi.

linux.copy.couldntsaveallyoursettingsyoureditsarestill = tidak dapat menyimpan semua pengaturan Anda. perubahan Anda masih ada di sini. coba lagi.

linux.copy.couldntsavethecopytrysavingtoanotherfolder = tidak dapat menyimpan salinan. coba simpan ke folder lain.

linux.copy.couldntsaveyouranswertryagain = tidak dapat menyimpan jawaban Anda. coba lagi.

linux.copy.couldntsaveyoursettingscheckthedetailsthent = tidak dapat menyimpan pengaturan Anda. periksa detailnya, lalu coba lagi.

linux.copy.couldntstartthesolstoneappcheckthedetailsth = tidak dapat memulai aplikasi solstone. periksa detailnya, lalu coba lagi.

linux.copy.couldntverify = tidak dapat memverifikasi

linux.copy.couldntverifyjournalso = tidak dapat memverifikasi jurnal Anda, jadi tidak ada yang terhubung. coba lagi, atau tempel tautan pemasangan.

linux.copy.couldntworkoutthismarksotheresnothingtoco = tidak dapat menentukan tanda ini, jadi tidak ada yang dapat dibandingkan. pemasangan Anda saat ini tetap digunakan.

linux.copy.couldntworkoutyourjournalsmarksotheresnot = tidak dapat menentukan tanda jurnal itu, jadi tidak ada yang dapat dibandingkan. dapatkan tautan pemasangan baru dari jurnal Anda, lalu coba lagi.

linux.copy.countwaitingsync = { $count } menunggu sinkronisasi

linux.copy.d1 = selama sumber ini aktif, aplikasi solstone menerima tangkapan layar yang Anda ambil di komputer ini, dan jurnal Anda menyimpan masing-masing pada menit saat Anda mengambilnya.

linux.copy.d10 = sebagian alat tangkapan layar menyimpan hanya saat Anda memintanya, dan tangkapan layar yang tidak disimpan tidak masuk.

linux.copy.d15 = selengkapnya tentang ini

linux.copy.d8 = tidak dapat menemukan folder Cuplikan Layar di komputer ini. pilih folder tempat tangkapan layar Anda disimpan.

linux.copy.d8pickertitle = pilih folder tempat tangkapan layar Anda disimpan

linux.copy.desktopactivity = aktivitas desktop

linux.copy.desktopactivityisonwheneverthesolstoneapptak = aktivitas desktop aktif setiap kali aplikasi solstone menerima layar Anda, dan jeda berlaku untuk keduanya. aplikasi solstone menerima aplikasi, judul jendela, alamat web, dan waktu aktif atau periode tanpa aktivitas yang Anda bagikan dengannya, dan semuanya masuk ke jurnal Anda.

linux.copy.doesthismatchyourjournal = cocok dengan jurnal Anda?

linux.copy.drawcursor = tampilkan kursor

linux.copy.enterawholenumbergreaterthan0 = masukkan bilangan bulat lebih besar dari 0.

linux.copy.foundjournalthiscomputer = jurnal Anda ditemukan di komputer ini

linux.copy.from = dari { $folder }

linux.copy.getafreshlink = dapatkan tautan baru

linux.copy.gethelp = dapatkan bantuan

linux.copy.healthdetails = detail kesehatan sistem

linux.copy.heldinvitechecking = memeriksa…

linux.copy.heldinvitediscard = buang undangan

linux.copy.heldinviteneedsupdatebody = undangan ini memerlukan versi jurnal Anda yang lebih baru yang mendukung berbagi. undangan tetap tersimpan di perangkat ini, sehingga Anda tidak perlu meminta dikirim ulang. setelah jurnal Anda diperbarui, coba lagi.

linux.copy.heldinviteneedsupdatetitle = jurnal Anda belum dapat membuka undangan ini

linux.copy.heldinvitenotreadybody = jurnal Anda masih disiapkan atau dipulihkan. undangan tetap tersimpan di perangkat ini, sehingga Anda tidak perlu meminta dikirim ulang. selesaikan prosesnya di jurnal Anda, lalu coba lagi.

linux.copy.heldinvitenotreadytitle = jurnal Anda belum siap

linux.copy.heldinvitestillneedsupdate = baru saja diperiksa. jurnal Anda masih belum dapat membuka undangan ini.

linux.copy.heldinvitestillnotready = baru saja diperiksa. jurnal Anda masih disiapkan atau dipulihkan.

linux.copy.heldinviteunreachable = tidak dapat memeriksa jurnal Anda saat ini. undangan tetap tersimpan di perangkat ini. coba lagi sebentar lagi.

linux.copy.help = bantuan

linux.copy.helpreport = laporkan masalah

linux.copy.intake = penerimaan

linux.copy.intakeisntrunning = penerimaan tidak berjalan.

linux.copy.intakeispauseduntilyouresume = penerimaan dijeda sampai Anda melanjutkannya.

linux.copy.intakeisrunning = penerimaan berjalan.

linux.copy.journal = jurnal

linux.copy.journal3 = jurnal Anda

linux.copy.journaldetails = detail jurnal

linux.copy.journallinkinvalidbody = salin tautan lengkap dari obrolan Anda dan buka lagi.

linux.copy.journallinkinvalidtitle = tautan jurnal ini tidak valid.

linux.copy.journalneedsupdatebeforeit = jurnal Anda perlu diperbarui sebelum dapat menerima catatan ini. catatan ini menunggu di komputer ini.

linux.copy.journalsetupaction = siapkan jurnal di komputer ini

linux.copy.journalsetupfailed = tidak dapat menyiapkan jurnal Anda. jalankan { $literal1 } di terminal untuk melihat apa yang perlu perhatian.

linux.copy.journalsetupinbrowser = selesaikan penyiapan di browser Anda.

linux.copy.journalsetupinstall = instal jurnal

linux.copy.journalsetupnotinstalled = jurnal belum diinstal di komputer ini.

linux.copy.journalsetupopenfailed = jurnal Anda sudah disiapkan, tetapi browser tidak terbuka. jalankan { $literal1 } di terminal untuk menyelesaikan penyiapan.

linux.copy.journalsetuppreparing = menyiapkan jurnal Anda…

linux.copy.keepdesktopactivityonwhilepaused = biarkan aktivitas desktop aktif saat dijeda

linux.copy.lastchecked = terakhir diperiksa

linux.copy.lastdelivery = pengiriman terakhir

linux.copy.lastdeliveryvalue = pengiriman terakhir: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = linux tidak mengelompokkan jendela pribadi.

linux.copy.mark = tanda

linux.copy.markunavailable = tanda tidak tersedia

linux.copy.markunavailablesecond = tidak tersedia

linux.copy.moveit = pindahkan

linux.copy.movesolstonetmux = pindahkan solstone for { $literal1 } ke sini?

linux.copy.needahandreachahumanwerehappytohelp = butuh bantuan? hubungi kami. kami senang membantu.

linux.copy.needattention = perlu perhatian

linux.copy.needsattention = perlu perhatian

linux.copy.newpairingcancelled = pemasangan baru dibatalkan

linux.copy.newpairingcancelledyourcurrentpairingstaysin = pemasangan baru dibatalkan. pemasangan Anda saat ini tetap digunakan.

linux.copy.nologfilesareavailableyettryagainafterusing = belum ada file log yang tersedia. coba lagi setelah menggunakan aplikasi.

linux.copy.norecentlogsareavailableyettryagainafterusi = belum ada log terbaru yang tersedia. coba lagi setelah menggunakan aplikasi.

linux.copy.notpresented = tidak · diberikan

linux.copy.notesprogress = { $count ->
   *[other] { $sent } dari { $found } catatan di jurnal Anda
    }

linux.copy.nothingthiscomputerhaskept = tidak satu pun yang disimpan komputer ini masuk ke jurnal tersebut melalui tautan ini. Anda mungkin menempel tautan yang salah, atau ada yang tidak beres. dapatkan tautan pemasangan baru dari jurnal Anda dan coba lagi, atau kirim email ke { $literal1 } dan kami akan membantu.

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = yang sedang menunggu tidak akan masuk ke jurnal Anda sampai Anda melakukannya.

linux.copy.noticealerts = notifikasi di komputer ini

linux.copy.noticealertsoff = nonaktif. aktifkan ini untuk menerima spanduk desktop melalui sesi desktop Anda.

linux.copy.noticealertson = aktif. notifikasi baru tampil sebagai spanduk desktop.

linux.copy.noticeapionly = riwayat notifikasi belum siap di jurnal Anda. perbarui jurnal Anda untuk membukanya di sini.

linux.copy.noticedenied = komputer ini tidak dapat membuka riwayat notifikasi.

linux.copy.noticeheadless = instalasi baris perintah tanpa desktop tidak menampilkan spanduk. buka riwayat notifikasi di jurnal Anda saja.

linux.copy.noticehistory = riwayat notifikasi

linux.copy.noticehistorybody = buka notifikasi yang tersimpan di jurnal Anda.

linux.copy.noticehistoryopen = buka riwayat notifikasi

linux.copy.noticelocked = buka kunci jurnal Anda, lalu coba buka riwayat notifikasi lagi.

linux.copy.noticeportal = sebagian desktop linux tidak membuka aplikasi saat Anda mengeklik spanduk. jika tidak terjadi apa-apa saat spanduk diklik, buka riwayat notifikasi di sini.

linux.copy.noticesection = notifikasi

linux.copy.noticeunavailable = tidak ada layanan notifikasi desktop yang merespons di sesi ini. riwayat notifikasi tetap berfungsi di sini.

linux.copy.noticeunsupported = jurnal Anda belum memiliki riwayat notifikasi.

linux.copy.notpaired = belum dipasangkan

linux.copy.notreachingyourjournalrightnow = tidak dapat terhubung ke jurnal Anda saat ini

linux.copy.notthisdevice = tidak ada di perangkat ini

linux.copy.notyet = belum

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = jurnal Anda sudah memiliki vault bernama { $vault } dari perangkat lain. jika Anda melanjutkan, perubahan dari kedua perangkat masuk ke jurnal Anda.

linux.copy.obsidianwarningdate = jurnal Anda sudah memiliki vault bernama { $vault } dari perangkat lain, terakhir diperbarui { $date }. jika Anda melanjutkan, perubahan dari kedua perangkat masuk ke jurnal Anda.

linux.copy.obsidianwarningdevice = jurnal Anda sudah memiliki vault bernama { $vault } dari { $device }. jika Anda melanjutkan, perubahan dari kedua perangkat masuk ke jurnal Anda.

linux.copy.obsidianwarningdevicedate = jurnal Anda sudah memiliki vault bernama { $vault } dari { $device }, terakhir diperbarui { $date }. jika Anda melanjutkan, perubahan dari kedua perangkat masuk ke jurnal Anda.

linux.copy.off = nonaktif

linux.copy.offmeansnonethreegoes = nonaktif berarti tidak satu pun dari ketiganya masuk ke jurnal Anda, apa pun yang sedang terjadi di desktop Anda.

linux.copy.ofinyourjournal = { $done } dari { $total } di jurnal Anda

linux.copy.omittedbytes = { $count ->
   *[other] { $break }[{ $formatted } byte dilewati]{ $break }
}

linux.copy.on = aktif

linux.copy.openthenetworkappinyourjournalandgetapairi = buka tampilan jaringan di jurnal Anda dan dapatkan tautan pemasangan.

linux.copy.openyourjournal = buka jurnal Anda

linux.copy.otherfilesinstaywheretheyare = file lain di { $folder } tetap di tempatnya.

linux.copy.pairadevice = pasangkan perangkat

linux.copy.pairagain = pasangkan lagi

linux.copy.pairing = memasangkan…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = pemasangan dibatalkan. dapatkan tautan pemasangan baru dari jurnal Anda saat Anda siap.

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = pemasangan tidak berhasil. dapatkan tautan pemasangan baru dari jurnal Anda dan coba lagi.

linux.copy.pairinglink = tautan pemasangan

linux.copy.partthisvaultcant = sebagian vault ini tidak dapat dibaca. periksa izin pada folder di dalamnya. bagian lain dari vault terus masuk ke jurnal Anda.

linux.copy.pasteapairinglinkfromyourjournal = tempel tautan pemasangan dari jurnal Anda.

linux.copy.pastepairinglink = tempel tautan pemasangan

linux.copy.pause = jeda

linux.copy.paused = dijeda

linux.copy.pausing = menjeda…

linux.copy.quit = keluar dari solstone

linux.copy.quitfailed = tidak dapat menghentikan aplikasi solstone. coba lagi.

linux.copy.readinglogs = membaca log…

linux.copy.readrecentlogs = baca log terbaru

linux.copy.readsettingsagain = baca pengaturan lagi

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = baca log di bawah, lalu pilih apakah akan menyimpan salinan.

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = baca log terbaru aplikasi solstone sebelum menyimpan salinan untuk laporan dukungan. tidak ada yang dikirim dari sini.

linux.copy.recentlogs = log terbaru

linux.copy.restarting = memulai ulang…

linux.copy.restartneeded = perlu mulai ulang

linux.copy.restartthesolstoneapp = mulai ulang aplikasi solstone

linux.copy.resume = lanjutkan

linux.copy.resuming = melanjutkan…

linux.copy.s1 = tangkapan layar

linux.copy.s10counting = memeriksa…

linux.copy.s10today = mulai dari hari ini

linux.copy.s11 = pilih seberapa jauh ke belakang untuk memulai, lalu masukkan tangkapan layarnya.

linux.copy.s12 = tidak dapat menghitung tangkapan layar Anda.

linux.copy.s14 = tangkapan layar yang sudah ada di jurnal Anda tetap di sana jika Anda menghapusnya dari folder.

linux.copy.s15 = yang sudah ada di jurnal Anda tetap ada saat Anda menjeda atau menonaktifkan ini.

linux.copy.s16computer = tangkapan layar yang Anda ambil saat dijeda tidak masuk.

linux.copy.s17 = tangkapan layar yang sudah ada di jurnal Anda tidak dimasukkan lagi.

linux.copy.s19 = menunggu dikirim ke jurnal Anda

linux.copy.s21 = menunggu pembaruan jurnal. tangkapan layar Anda menunggu di komputer ini.

linux.copy.s22 = folder

linux.copy.s23 = hanya yang dapat dikenali aplikasi solstone sebagai tangkapan layar yang masuk.

linux.copy.s7 = dari sebelum hari ini

linux.copy.s9 = Anda akan melihat jumlah tangkapan layar sebelum ada yang masuk.

linux.copy.saveacopy = simpan salinan…

linux.copy.savesettings = simpan pengaturan

linux.copy.saving = menyimpan…

linux.copy.savingcopy = menyimpan salinan…

linux.copy.savingwritesexactlythepreviewabove = yang disimpan persis sama dengan pratinjau di atas.

linux.copy.screen = layar

linux.copy.screenandaudioarepauseduntilyouresumedesktop = layar dan audio dijeda sampai Anda melanjutkannya. aktivitas desktop tetap berjalan.

linux.copy.screenandaudiostillpausedesktopactivitykeeps = jika ini diaktifkan, jeda akan menghentikan layar dan audio tetapi membiarkan aktivitas desktop tetap aktif.

linux.copy.screenaudiodesktopactivity = layar, audio, dan aktivitas desktop

linux.copy.screenintakeiswaiting = penerimaan layar menunggu

linux.copy.screenshotslookback76 = 30 hari terakhir

linux.copy.screenshotslookback77 = 6 bulan terakhir

linux.copy.screenshotslookback78 = setahun terakhir

linux.copy.screenshotslookback79 = semuanya

linux.copy.screenshotslookback80 = tidak ada dari sebelum hari ini

linux.copy.screenshotsprogress = { $count ->
   *[other] { $done } dari { $total } tangkapan layar di jurnal Anda
    }

linux.copy.seconds = detik

linux.copy.segmentinterval = interval segmen

linux.copy.settings = pengaturan

linux.copy.settingsactivityonlyhelp = aktivitas desktop saja, dengan layar dan suara nonaktif.

linux.copy.settingssaved = pengaturan disimpan.

linux.copy.solstoneappcantread = aplikasi solstone tidak dapat membaca vault ini. periksa apakah foldernya ada dan drive tempatnya berada terhubung. tidak ada yang berubah di jurnal Anda selama vault tidak dapat dijangkau.

linux.copy.solstoneappcouldntsave = aplikasi solstone tidak dapat menyimpan posisinya untuk vault ini. periksa apakah komputer ini memiliki ruang kosong.

linux.copy.solstoneappdidntfind = aplikasi solstone tidak menemukan vault di komputer ini. pilih foldernya saja.

linux.copy.solstoneapptakesnotesone = aplikasi solstone menerima catatan dari satu vault di komputer ini. semuanya masuk ke jurnal Anda, lalu setiap catatan saat berubah. vault Anda tetap seperti semula.

linux.copy.somenotescouldntgo = beberapa catatan tidak dapat masuk ke jurnal Anda. aplikasi solstone mencobanya lagi saat dimulai berikutnya.

linux.copy.somethingansweredinsteadjournal = sesuatu selain jurnal Anda yang menjawab

linux.copy.somethingansweredthiscomputerat = ada sesuatu yang menjawab komputer ini di { $address }, dan itu bukan jurnal yang dipasangkan dengan komputer ini. ini mungkin perangkat lain yang kini menggunakan alamat itu, atau jurnal Anda jika identitasnya diatur ulang. jika tanda di bawah "yang menjawab" cocok dengan yang ditampilkan jurnal Anda sekarang, pasangkan komputer ini lagi.

linux.copy.somethingansweredthiscomputerthrough = ada sesuatu yang menjawab komputer ini melalui relai, dan itu bukan jurnal yang dipasangkan dengan komputer ini. ini kurang pasti dibandingkan koneksi langsung.

linux.copy.starting = memulai…

linux.copy.startpaused = mulai dalam keadaan dijeda

linux.copy.startthesolstoneapp = mulai aplikasi solstone

linux.copy.statusunavailable = status tidak tersedia

linux.copy.syncingjournal = menyinkronkan ke jurnal Anda…

linux.copy.takestmuxsessionsallit = menerima sesi { $literal1 } Anda, dan semuanya masuk ke jurnal Anda. perlu { $literal1 } di komputer ini, dan berfungsi melalui { $literal2 } serta tanpa desktop.

linux.copy.terminal = terminal

linux.copy.thatdoesntmatch = itu tidak cocok

linux.copy.thatfolderisntobsidian = folder itu bukan vault { $literal1 }, jadi aplikasi solstone tidak menambahkannya. pilih folder vault itu sendiri.

linux.copy.thatfoldersnamecan = nama folder itu tidak dapat menjadi nama vault di jurnal Anda. ganti nama folder lalu coba lagi.

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = tautan pemasangan itu tidak dapat dibaca aplikasi solstone. dapatkan tautan pemasangan baru dari jurnal Anda dan coba lagi.

linux.copy.thefolderisntonthiscomputer = folder { $folder } sudah tidak ada di komputer ini.

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[pratinjau log dibatasi; mungkin ada teks log lain yang tersedia]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = pemasangan berubah saat Anda memeriksa tandanya. periksa tanda saat ini sebelum mengonfirmasi.

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = waktu pemasangan sudah habis. dapatkan tautan pemasangan baru dari jurnal Anda, lalu coba lagi.

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = perubahan pada "aktivitas saja" berlaku saat berikutnya aplikasi solstone dimulai.

linux.copy.thesolstoneappcannowconnecttoyourjournal = aplikasi solstone sekarang dapat terhubung ke jurnal Anda.

linux.copy.thesolstoneapphasntansweredyetcheckforades = aplikasi solstone belum menjawab. periksa apakah ada pertanyaan berbagi desktop, lalu periksa status.

linux.copy.thesolstoneapprestartedwithyoursavedsettings = aplikasi solstone dimulai ulang dengan pengaturan tersimpan Anda.

linux.copy.thewindowcouldntstartopenxfordetails = jendela tidak dapat dimulai. buka { $path } untuk detail.

linux.copy.thewindowcouldntstarttryopeningitagain = jendela tidak dapat dimulai. coba buka lagi.

linux.copy.thewindowneedsgtk46ornewercouldntloadits = jendela memerlukan { $literal1 } 4.6 atau lebih baru. tidak dapat memuat pustaka desktopnya. buka { $path } untuk detail.

linux.copy.thisisjournal = ini jurnal Anda

linux.copy.thismovessolstonetmuxinto = ini memindahkan solstone for { $literal1 } ke aplikasi ini, dan aplikasi itu berhenti untuk selamanya. apa yang masih menunggu di sana akan masuk ke jurnal Anda melalui aplikasi ini, dan apa pun yang tidak dapat masuk tetap berada di komputer ini. jika aplikasi ini belum dipasangkan, aplikasi ini dipasangkan dengan jurnal yang digunakan solstone for { $literal1 }.

linux.copy.thisstartsthesolstoneappnow = ini memulai aplikasi solstone sekarang. membuka jendela ini saja tidak memulai penerimaan.

linux.copy.thisstartsthesolstoneappnowandatsigninopen = ini memulai aplikasi solstone sekarang dan saat masuk. membuka jendela ini saja tidak memulai penerimaan.

linux.copy.toolargebring = terlalu besar untuk dimasukkan

linux.copy.tryagain = coba lagi

linux.copy.turningthisoffstopsbringing = menonaktifkan ini menghentikan pemasukan perubahan. apa yang sudah ada di jurnal Anda tetap di sana, dan apa yang menunggu tetap berada di komputer ini sampai Anda mengaktifkannya lagi.

linux.copy.turnoff = nonaktifkan

linux.copy.unavailable = tidak tersedia

linux.copy.updateshow = jika pembaruan otomatis aktif, aplikasi diperbarui bersama jurnal Anda saat penginstal solstone menyiapkan keduanya di komputer ini. jika tidak, jalankan penginstal solstone lagi dengan --upgrade.

linux.copy.updatesjournalversion = versi jurnal

linux.copy.usethisvault = gunakan vault ini

linux.copy.vault = vault

linux.copy.vaultsthiscomputer = vault di komputer ini

linux.copy.vaultwiththisnameis = vault dengan nama ini sudah ada di jurnal Anda

linux.copy.versionvalue = versi aplikasi: { $value }

linux.copy.viewdetails = lihat detail

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = menunggu aplikasi solstone menjawab. jika desktop Anda menanyakan apa yang akan dibagikan, tentukan pilihan Anda di sana.

linux.copy.waitingforyoutoconfirmyourjournalsmark = menunggu Anda mengonfirmasi tanda jurnal Anda

linux.copy.waitingjournalupdate = menunggu pembaruan jurnal

linux.copy.waitingreachjournal = menunggu untuk sampai ke jurnal Anda

linux.copy.waitingtosync = menunggu sinkronisasi

linux.copy.waitingvalue = menunggu sinkronisasi: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = alamat web (mengaktifkan aksesibilitas desktop)

linux.copy.whatanswered = yang menjawab

linux.copy.windowtitles = judul jendela

linux.copy.windowtitlesleftoutofdesktopactivity = judul jendela yang tidak disertakan dalam aktivitas desktop

linux.copy.yesthisismyjournal = ya, ini jurnal saya

linux.copy.your = Anda

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = pemasangan Anda saat ini tetap digunakan sampai Anda mengonfirmasi tanda ini.

linux.copy.yourjournalnotsetupyet = jurnal Anda, belum disiapkan

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = tanda jurnal Anda sudah dikonfirmasi, tetapi aplikasi solstone tidak dapat dimulai ulang. coba lagi.

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = tanda jurnal Anda sudah dikonfirmasi, tetapi aplikasi solstone perlu perhatian. periksa detailnya, lalu coba lagi.

linux.copy.yourjournalsmarkunavailablerightnow = tanda jurnal Anda, tidak tersedia saat ini

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = pengaturan Anda sudah disimpan, tetapi aplikasi solstone tidak dapat dimulai ulang. coba lagi.

linux.copy.yoursettingsaresavedrestartthesolstoneappto = pengaturan Anda sudah disimpan. mulai ulang aplikasi solstone untuk menggunakannya sekarang.

linux.copy.yoursettingschangedoutsidethiswindowreadthem = pengaturan Anda berubah di luar jendela ini. baca ulang sebelum menyimpan.

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = Anda menyatakan tanda ini tidak cocok dengan yang ditampilkan jurnal Anda. pemasangan Anda saat ini tetap digunakan. dapatkan tautan pemasangan baru dari jurnal Anda, atau kirim email ke { $literal1 } dan kami akan membantu.

linux.desktop.anothercopyisalreadyrunning = salinan lain aplikasi solstone sudah berjalan (memegang { $busname }), jadi yang ini tidak dimulai. untuk memeriksanya, jalankan: { $statuscommand }

linux.desktop.clipboardcommandexitedunsuccessfully = perintah papan klip berakhir dengan kegagalan

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = tidak dapat membuka jurnal Anda. tunggu aplikasi solstone terhubung kembali, lalu coba lagi.

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = tidak dapat menyalin. jalankan `{ $literal1 } about` untuk memilih dan menyalin versi Anda.

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = tidak dapat menyalin tanpa { $value1 }. instal alat itu, atau jalankan `{ $literal1 } about` untuk memilih dan menyalin versi Anda.

linux.desktop.observercommandmustberoutedbytherunloopowne = perintah observer harus dirutekan oleh pemilik run-loop

linux.doctor.cantreachyourdesktopxlogoutandbackintore = tidak dapat terhubung ke desktop Anda ({ $value1 }); keluar dari sesi lalu masuk lagi untuk memulihkannya

linux.doctor.couldnotreachthesessionbustocheckthepaneli = tidak dapat terhubung ke session bus untuk memeriksa ikon panel

linux.doctor.couldnotreadloginsessionsx = tidak dapat membaca sesi masuk: { $error }

linux.doctor.couldnotstarttheprobex = tidak dapat memulai uji koneksi: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = { $literal1 } tidak disetel; mulai { $literal2 } dari sesi grafis { $literal3 }

linux.doctor.failedcount = { $count ->
   *[other] { $count } gagal
    }

linux.doctor.followingsessionxwayland = mengikuti sesi { $session } (wayland)

linux.doctor.followingsessionxx11onx = mengikuti sesi { $session } (x11 di { $display })

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 } memerlukan ekstensi; jalankan { $literal2 }

linux.doctor.gstreamerelements = { $count ->
   *[other] elemen { $literal1 } { $elements } tidak ada; instal paket plugin { $literal2 } serta good/base
    }

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = inisialisasi { $literal1 } gagal: { $error }; instal { $literal1 } 1.x

linux.doctor.label.desktopsession = sesi desktop

linux.doctor.label.fail = gagal

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = t/a

linux.doctor.label.ok = ok

linux.doctor.label.panelicon = ikon panel

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = jenis sesi

linux.doctor.label.synchealth = kondisi sinkronisasi

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = peringatan

linux.doctor.label.x11capture = tangkapan x11

linux.doctor.nodesktopsessionofyoursonthis = tidak ada sesi desktop Anda di komputer ini; layar dan audio membutuhkannya

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = tidak ada sesi desktop Anda di komputer ini; layar dan audio menunggu sampai Anda masuk ke sesi di sini (sesi yang Anda buka dari jarak jauh tidak dihitung)

linux.doctor.notapplicablenognomeshellonthesessionbus = tidak berlaku (tidak ada { $literal1 } Shell di session bus)

linux.doctor.notapplicablenox11display = tidak berlaku (tidak ada display { $literal1 })

linux.doctor.notapplicablewaylandsession = tidak berlaku (sesi wayland)

linux.doctor.notregisterednotneededonx11usingximagesrc = tidak terdaftar; tidak diperlukan di { $literal1 } (menggunakan { $literal2 })

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = ok{ $ws1 }pendaftaran browser{ $ws2 }chrome, chromium, edge, dan firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = ok{ $ws1 }firefox (snap){ $ws2 }diizinkan memulai aplikasi solstone

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = ok{ $ws1 }firefox (snap){ $ws2 }meminta izin Anda sekali untuk memulai aplikasi solstone

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = { $literal1 } tidak terdaftar di session bus; instal/mulai { $literal2 }

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = { $literal1 } terdaftar di session bus

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = pipewiresrc, vp8enc, dan webmmux tersedia

linux.doctor.probepanickedinspectservicelogsandretry = pemeriksaan mengalami panic; periksa log layanan lalu coba lagi

linux.doctor.pulseaudiocompatibleserverreachable = server yang kompatibel dengan { $literal1 } dapat dijangkau

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = server yang kompatibel dengan { $literal1 } tidak dapat dijangkau: { $error }; mulai { $literal2 } Pulse atau { $literal1 }

linux.doctor.screenaudioanddesktopactivityareoff = layar, audio, dan aktivitas desktop nonaktif

linux.doctor.sessionbusprobefailedxstartagraphicalsession = uji koneksi session bus gagal: { $error }; mulai sesi grafis dan pastikan { $literal1 } sudah terinstal

linux.doctor.sessionbusunreachablexstartagraphicalsession = session bus tidak dapat dijangkau: { $error }; mulai sesi grafis dan pastikan { $literal1 } sudah terinstal

linux.doctor.summary = { $ws1 }doctor: 10 pemeriksaan, { $failed }, { $warnings }

linux.doctor.systemctlusernotreachableruninsideasystemdus = { $literal1 } tidak dapat dijangkau; jalankan di dalam sesi systemd akun Anda

linux.doctor.systemctlusernotreachablexruninsideasystemd = { $literal1 } tidak dapat dijangkau: { $error }; jalankan di dalam sesi systemd akun Anda

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = ekstensi { $literal1 } sudah terinstal tetapi nonaktif; jalankan { $literal2 }

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = ekstensi { $literal1 } aktif tetapi ikon panel belum muncul; keluar dari sesi lalu masuk lagi jika tetap begitu

linux.doctor.thepaneliconextensionisinstalledlogoutandba = ekstensi ikon panel sudah terinstal; keluar dari sesi lalu masuk lagi untuk menyelesaikannya

linux.doctor.thisdesktopcanshowthepanelicon = desktop ini dapat menampilkan ikon panel

linux.doctor.timedoutafter2schecktheuserdbussessionand = waktu habis setelah 2 dtk; periksa sesi D-Bus pengguna dan { $literal1 }

linux.doctor.unrecognizedsessiontypexwaylandorx11required = jenis sesi '{ $value }' tidak dikenal; perlu { $literal1 } atau { $literal2 }

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = peringatan{ $ws1 }pendaftaran browser{ $ws2 }tidak ada atau usang untuk { $value1 }; mulai aplikasi solstone untuk menulisnya lagi

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = peringatan{ $ws1 }chromium (snap){ $ws2 }tidak dapat terhubung ke aplikasi solstone; snap chromium tidak memiliki cara untuk memulainya. gunakan chrome, edge, atau firefox

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = peringatan{ $ws1 }firefox (snap){ $ws2 }meminta izin Anda sekali untuk memulai aplikasi solstone; doctor tidak dapat membaca jawaban Anda

linux.doctor.warnfirefoxsnaprefusedaskagain = peringatan{ $ws1 }firefox (snap){ $ws2 }Anda memberi tahu desktop Anda agar tidak mengizinkan firefox memulai aplikasi solstone, jadi tidak ada yang diterima darinya. untuk ditanya lagi, jalankan:{ $ws3 }{ $command }

linux.doctor.warningcount = { $count ->
   *[other] { $count } peringatan
    }

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = peringatan{ $ws1 }{ $id }{ $ws1 }tidak dapat terhubung ke aplikasi solstone dari dalam flatpak; gunakan chrome, edge, atau firefox yang diinstal di luar flatpak

linux.doctor.wayland = wayland

linux.doctor.x11randrandximagesrcavailable = { $literal1 } RandR dan { $literal2 } tersedia

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = { $literal1 } RandR tidak tersedia: { $error }; periksa { $literal2 } dan dukungan RandR server X

linux.doctor.x11usingximagesrccapture = x11 (menggunakan { $literal1 })

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 }; periksa apakah { $literal1 } berjalan

linux.doctor.xdgsessiontypenotsetwaylandor = { $literal1 } tidak disetel; perlu { $literal2 } atau { $literal3 }

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = { $literal1 } tidak ada; instal paket plugin good { $literal2 }

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = sesi desktop Anda bukan yang ada di depan layar; layar dan audio menunggu sampai sesi ini aktif di depan layar

linux.export.savingfromjournal = menyimpan salinan dari jurnal Anda.

linux.folders.addfolder = tambahkan folder

linux.folders.addfolderplus = + tambahkan folder

linux.folders.allfolders = semua folder

linux.folders.alreadyadded = { $folder } sudah ditambahkan.

linux.folders.backfillstatus = hari-hari sebelumnya diproses setelah hari-hari terakhir. ikuti progresnya di status pada jurnal Anda.

linux.folders.bringinmany = masukkan { $count } item

linux.folders.bringinolder = masukkan file lama

linux.folders.bringinone = masukkan 1 item

linux.folders.cantreadmany = tidak dapat membaca { $count } file.

linux.folders.cantreadone = tidak dapat membaca 1 file.

linux.folders.checkingfolder = memeriksa folder ini…

linux.folders.chooseatleastone = pilih setidaknya satu jenis untuk dimasukkan.

linux.folders.choosefolder = pilih folder

linux.folders.cli = folder: { $state }

linux.folders.estdays = { $count ->
   *[other] { $display } hari
    }

linux.folders.estgloss = file yang diubah dalam rentang 5 menit berbagi satu segmen. file yang masuk hanya sebagai detail tidak memerlukan pemikiran.

linux.folders.estheading = perkiraan pekerjaan di jurnal Anda

linux.folders.estoffline = perkiraan jurnal tidak tersedia saat jurnal Anda offline. Anda tetap dapat mengonfirmasi dan file akan menunggu di komputer ini.

linux.folders.estsegments = { $count ->
   *[other] ~{ $display } segmen
    }

linux.folders.estthoughts = { $count ->
   *[other] ~{ $display } pemikiran
    }

linux.folders.facetheading = faset (opsional)

linux.folders.facethelpactive = segmen baru dari folder ini masuk ke { $facet }.

linux.folders.facethelpnone = pilih faset untuk menambahkannya ke setiap segmen dari folder ini.

linux.folders.facethelpsetup = setiap segmen dari folder ini masuk ke { $facet }.

linux.folders.facetjournalupdate = perbarui jurnal Anda untuk memilih faset.

linux.folders.facetnone = tidak ada

linux.folders.facetoffline = faset tidak tersedia selama jurnal Anda offline.

linux.folders.facetunpaired = hubungkan jurnal untuk memilih faset.

linux.folders.fallbackmany = isi { $count } file tidak dapat ditambahkan, jadi hanya detailnya yang masuk.

linux.folders.fallbackone = isi 1 file tidak dapat ditambahkan, jadi hanya detailnya yang masuk.

linux.folders.finishsetup = selesaikan penyiapan { $folder }.

linux.folders.intro = selama sumber ini aktif, aplikasi solstone menerima perubahan dari folder yang Anda pilih dan menambahkannya ke jurnal Anda dalam segmen lima menit.

linux.folders.journalupdate = menunggu pembaruan jurnal. perubahan menunggu di komputer ini.

linux.folders.kind.documents = dokumen

linux.folders.kind.documents.desc = PDF dan dokumen yang lebih panjang. revisi masuk setelah satu jam tanpa disimpan lagi.

linux.folders.kind.notes = catatan

linux.folders.kind.notes.desc = catatan Markdown dan teks. perubahan masuk saat Anda mengeditnya.

linux.folders.kind.other = file lain (hanya nama dan detail)

linux.folders.kind.other.desc = penginstal, audio, video, dan file lainnya. hanya nama, ukuran, dan detail file yang masuk, tidak pernah isi file.

linux.folders.kind.photos = foto

linux.folders.kind.photos.desc = foto dan gambar lainnya.

linux.folders.kind.screenshots = tangkapan layar

linux.folders.kind.screenshots.desc = tangkapan layar yang disimpan di folder ini.

linux.folders.kind.transcripts = transkrip

linux.folders.kind.transcripts.desc = subtitel dan transkrip yang disimpan.

linux.folders.kindsgoingforward = perubahan pada jenis ini berlaku ke depannya. yang sudah ada di jurnal Anda tetap ada.

linux.folders.label = folder

linux.folders.many = { $count } folder

linux.folders.missing = { $folder } sudah tidak ada di komputer ini.

linux.folders.mount.confirmaction = baca dari mount ini

linux.folders.mount.confirmempty = ini mengizinkan aplikasi solstone membaca file di folder ini yang mungkin cocok dengan pilihan Anda dari drive yang di-mount ini, yang mungkin mengunduhnya melalui jaringan, dan menambahkan file yang cocok ke jurnal Anda. hanya file yang mungkin cocok dengan jenis dan rentang yang Anda pilih yang dibaca, beberapa sekaligus. aplikasi solstone menghapus setiap salinan sementara segera setelah file masuk ke jurnal Anda, sementara salinan apa pun yang di-cache oleh mount sendiri tetap ada sampai mount membersihkannya.

linux.folders.mount.confirmsize = { $count ->
   *[other] ini mengizinkan aplikasi solstone membaca { $formatted } file (sekitar { $size }) dari drive yang di-mount ini, yang mungkin mengunduhnya melalui jaringan, dan menambahkan file yang cocok ke jurnal Anda. hanya file yang mungkin cocok dengan jenis dan rentang yang Anda pilih yang dibaca, beberapa sekaligus. aplikasi solstone menghapus setiap salinan sementara segera setelah file masuk ke jurnal Anda, sementara salinan apa pun yang di-cache oleh mount sendiri tetap ada sampai mount membersihkannya.
}

linux.folders.mount.confirmtitle = baca file dari drive yang di-mount ini?

linux.folders.mount.heading = file di drive yang di-mount ini

linux.folders.mount.holdbackoff = { $count ->
   *[other] { $formatted } file ({ $size }) menunggu dicoba lagi setelah kesalahan pembacaan.
}

linux.folders.mount.holdmetered = { $count ->
   *[other] { $formatted } file ({ $size }) menunggu koneksi tidak terukur.
}

linux.folders.mount.holdpowersaver = { $count ->
   *[other] { $formatted } file ({ $size }) menunggu sampai Penghemat Daya nonaktif.
}

linux.folders.mount.holdsleeping = { $count ->
   *[other] { $formatted } file ({ $size }) menunggu sampai komputer ini bangun.
}

linux.folders.mount.offnote = membaca file di drive yang di-mount mungkin mengunduhnya melalui jaringan, jadi aplikasi solstone menahan pembacaan file dari mount sampai Anda mengaktifkan ini.

linux.folders.mount.onnote = hanya file yang mungkin cocok dengan jenis dan rentang yang Anda pilih yang dibaca, beberapa sekaligus. salinan apa pun yang di-cache oleh mount sendiri tetap ada sampai mount membersihkannya.

linux.folders.mount.previewoff = { $count ->
   *[other] { $formatted } file ({ $size }) di drive yang di-mount ini belum dapat masuk karena pembacaan darinya nonaktif.
}

linux.folders.mount.previewon = { $count ->
   *[other] mencakup { $formatted } file ({ $size }) untuk dibaca dari drive yang di-mount ini.
}

linux.folders.mount.reading = { $count ->
   *[other] membaca { $formatted } file ({ $size }) dari drive yang di-mount ini.
}

linux.folders.mount.toggle = baca file dari drive yang di-mount ini

linux.folders.mount.waitingoff = { $count ->
   *[other] { $formatted } file ({ $size }) menunggu karena pembacaan dari drive yang di-mount ini nonaktif.
}

linux.folders.needattentionmany = { $count } folder perlu perhatian

linux.folders.norepeat = item yang sudah ada di jurnal Anda tidak dimasukkan lagi.

linux.folders.nothinguntilconfirm = tidak ada dari folder ini yang masuk sampai Anda mengonfirmasi.

linux.folders.off = folder ini nonaktif. yang sudah ada di jurnal Anda tetap ada.

linux.folders.oncount = { $count ->
   *[other] { $count } aktif
    }

linux.folders.oneintro = selama sumber ini aktif, aplikasi solstone menerima perubahan dari { $folder } dan menambahkannya ke jurnal Anda dalam segmen lima menit.

linux.folders.openfolder = buka { $folder }

linux.folders.otheroff = hanya jenis yang Anda pilih yang masuk ke jurnal Anda. jika salah satu file tersebut terlalu besar atau tidak dapat dibaca, hanya nama dan detailnya yang masuk.

linux.folders.otheron = untuk file di luar jenis yang Anda pilih, termasuk jenis file yang tidak dikenal, hanya nama dan detail yang masuk ke jurnal Anda. file dari jenis yang Anda pilih yang terlalu besar atau tidak dapat dibaca juga masuk sebagai nama dan detail.

linux.folders.overlapbody = file di kedua tempat mungkin masuk ke jurnal Anda dua kali. Anda dapat memilih folder lain atau tetap menggunakan folder ini.

linux.folders.overlapchoose = pilih folder lain

linux.folders.overlapfact.folder = tumpang tindih dengan folder { $name } Anda.

linux.folders.overlapfact.obsidian = tumpang tindih dengan vault Obsidian Anda ({ $name }).

linux.folders.overlapfact.screenshots = tumpang tindih dengan folder tangkapan layar Anda ({ $name }).

linux.folders.overlapheading.folder = folder ini tumpang tindih dengan folder { $name } Anda.

linux.folders.overlapheading.obsidian = folder ini tumpang tindih dengan vault Obsidian Anda ({ $name }).

linux.folders.overlapheading.screenshots = folder ini tumpang tindih dengan folder tangkapan layar Anda ({ $name }).

linux.folders.overlapoverride = tetap gunakan folder ini

linux.folders.pageprogresscount = { $count ->
   *[other] { $done } dari { $total } item di jurnal Anda
    }

linux.folders.pausedcomputer = perubahan menunggu di komputer ini.

linux.folders.pausedcount = { $count ->
   *[other] { $count } dijeda
    }

linux.folders.pausedfolder = Anda menjeda sinkronisasi untuk folder ini. perubahan menunggu di komputer ini sampai Anda melanjutkannya.

linux.folders.photos.chooseinjournal = pilih apa yang masuk

linux.folders.photos.chooseolderinjournal = pilih foto lama di jurnal Anda

linux.folders.photos.exportgeneric = ini terlihat seperti ekspor foto. buka jurnal Anda untuk detailnya.

linux.folders.photos.exporttakeout = ini terlihat seperti ekspor Google Takeout. buka jurnal Anda untuk detailnya.

linux.folders.photos.futureonlynote = berlaku untuk foto baru yang ditambahkan ke depannya. foto lama tetap seperti semula kecuali Anda memindainya untuk dipilih di jurnal Anda.

linux.folders.photos.heading = foto di folder ini

linux.folders.photos.interpretation = jenis folder ini

linux.folders.photos.interpretationnote = koleksi foto pribadi memungkinkan jurnal Anda memilih dari foto bertanggal di folder ini. folder campuran tidak menyertakan foto kecuali foto itu bertanggal dan memiliki peringkat positif, keterangan, atau kata kunci, atau Anda menyertakannya di jurnal Anda.

linux.folders.photos.keeporiginals = simpan file foto asli

linux.folders.photos.keeporiginalsnote = salinan kecil dari foto yang dipilih masuk secara default. mengaktifkan opsi ini menyimpan file asli (maksimal 64 MB dalam format yang didukung) ke depannya untuk foto yang baru dipilih. foto yang sudah ada di jurnal Anda tetap seperti semula.

linux.folders.photos.mixed = folder campuran

linux.folders.photos.openjournal = buka di jurnal Anda

linux.folders.photos.personal = koleksi foto pribadi

linux.folders.photos.scanolder = pindai foto lama

linux.folders.photos.setupintro = aplikasi solstone memindai detail foto terlebih dahulu agar jurnal Anda dapat menghitung apa yang ada di sini. foto baru yang cocok masuk ke depannya, dan foto lama tetap seperti adanya sampai Anda memilih seberapa jauh ke belakang di jurnal Anda.

linux.folders.photos.spanactivityonly = rentang ini mencakup semua hal lain di folder ini. foto lama tetap seperti semula.

linux.folders.photos.status = { $count ->
   *[other] { $inJournal } dari { $selected } foto yang dipilih di jurnal Anda
}

linux.folders.photos.statuschoose = pemindaian selesai. buka jurnal Anda untuk melihat jumlah dan memilih apa yang masuk.

linux.folders.photos.statusinjournal = { $count ->
   *[other] { $display } foto di jurnal Anda
}

linux.folders.photos.statusnewonlyolder = menunggu foto baru. buka jurnal Anda untuk melihat jumlah dan memilih foto lama.

linux.folders.photos.statusnone = belum ada foto yang dipilih.

linux.folders.photos.statusolderscanned = foto lama sudah dipindai. buka jurnal Anda untuk melihat jumlah dan memilih seberapa jauh ke belakang.

linux.folders.photos.statusoriginals = { $count ->
   *[other] { $display } file asli dipilih
}

linux.folders.photos.statuspaused = pemilihan foto dijeda. tidak ada foto yang masuk.

linux.folders.photos.statusscanning = memindai detail foto… tidak ada foto yang masuk selama pemindaian.

linux.folders.photos.statusscanpaused = pemindaian foto dijeda. lanjutkan untuk menyelesaikan pemindaian detail.

linux.folders.photos.statusundated = { $count ->
   *[other] { $display } foto tanpa tanggal pengambilan. tinjau di jurnal Anda.
}

linux.folders.photos.statuswaitingnew = menunggu foto baru.

linux.folders.photos.unavailablecount = { $count ->
   *[other] { $display } foto tidak tersedia
}

linux.folders.photos.useselection = pilih foto bersama jurnal Anda

linux.folders.photos.useselectionoff = foto yang sudah ada tetap seperti semula. mengaktifkan ini hanya berlaku untuk foto baru yang ditambahkan ke depannya.

linux.folders.photos.useselectionon = aplikasi solstone membaca detail foto agar jurnal Anda dapat memilih foto mana yang akan dimasukkan sebelum aplikasi membaca file lengkapnya.

linux.folders.photos.waitingdevice = { $count ->
   *[other] { $display } foto menunggu di komputer ini
}

linux.folders.preview = pratinjau

linux.folders.previewcontentcount = { $count ->
   *[other] { $display } file dengan konten ({ $size })
    }

linux.folders.previewfailed = tidak dapat membaca folder ini untuk menghitung isinya.

linux.folders.previewmetacount = { $count ->
   *[other] { $display } file lain (hanya detail)
    }

linux.folders.previewspancount = { $count ->
   *[other] { $display } item · { $start } hingga { $end }
    }

linux.folders.previewzero = 0 item yang sudah ada dipilih

linux.folders.refused = aplikasi solstone tidak dapat membuka folder ini. pilih folder lain.

linux.folders.remove = keluarkan folder

linux.folders.removebody = tidak ada lagi dari folder ini yang akan masuk ke jurnal Anda. yang sudah ada di jurnal Anda tetap ada, dan tidak ada yang berubah di { $folder }.

linux.folders.removeheading = keluarkan { $folder } dari aplikasi solstone?

linux.folders.scopenote = termasuk subfolder. unduhan yang belum selesai menunggu sampai selesai; file tersembunyi dilewati.

linux.folders.startfromtoday = mulai dari hari ini

linux.folders.stays = yang sudah ada di jurnal Anda tetap ada jika Anda menghapus file dari folder, menjeda, atau menonaktifkan ini.

linux.folders.tileprogresscount = { $count ->
   *[other] { $folder } · { $display } dari { $total } di jurnal Anda
    }

linux.folders.two = { $first }, { $second }

linux.folders.unmounted = { $folder } tidak di-mount saat ini.

linux.folders.unpaired = perubahan menunggu di komputer ini sampai Anda menghubungkan jurnal.

linux.folders.unreadable = tidak dapat membaca { $folder }.

linux.folders.waiting = { $count } menunggu sinkronisasi

linux.folders.whatcomesin = yang masuk

linux.glow.close.a11y = tutup glow

linux.glow.editor.placeholder.a11y = pikiran yang diketik

linux.glow.guide.desktop.body = dalam mode suara, mikrofon Anda aktif, dan apa yang Anda bagikan langsung masuk ke jurnal Anda. glow juga mengajarkan jurnal Anda mengenali suara Anda sendiri.

linux.glow.guide.desktop.cta = mengerti

linux.glow.guide.desktop.title = cara kerja glow

linux.glow.guide.footer.desktop = mengetik membisukan mikrofon. beralih ke aplikasi lain, meminimalkan jendela, atau mengunci layar juga mengakhiri glow.

linux.glow.guide.motion.pause.a11y = jeda animasi

linux.glow.guide.motion.play.a11y = putar animasi

linux.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W, atau arahkan kursor ke × kanan atas

linux.glow.guide.tile.finish.title = selesai

linux.glow.guide.tile.open.caption.linux = Ctrl+G di aplikasi · baki sistem atau pengaturan glow

linux.glow.guide.tile.open.title = buka glow

linux.glow.guide.tile.type.caption.desktop = klik bagian tengah atau mulai mengetik

linux.glow.guide.tile.type.title = ketik saja

linux.glow.guide.tile.voice.caption.winlinux = klik tepi atau Ctrl+Shift+M

linux.glow.guide.tile.voice.title = kembali ke suara

linux.glow.home.action.hint.desktop = membuka ruang pribadi untuk berbicara atau mengetik ke jurnal Anda

linux.glow.menu.item = buka glow

linux.glow.mode.type.a11y = beralih ke mengetik

linux.glow.mode.voice.a11y = beralih ke suara

linux.glow.name = glow

linux.glow.settings.guide.button = tampilkan cara kerja glow

linux.glow.settings.inputs.heading = input

linux.glow.settings.mic.default = default sistem

linux.glow.settings.mic.label = mikrofon

linux.glow.settings.mic.listfailed = tidak dapat menampilkan daftar mikrofon

linux.glow.settings.mic.none = tidak ada mikrofon ditemukan

linux.glow.settings.mic.selectedmissing = { $name } tidak terhubung

linux.glow.settings.savefailed = tidak dapat menyimpan pengaturan glow Anda. coba lagi sebentar lagi.

linux.glow.settings.scene.garden = taman

linux.glow.settings.scene.heading = latar

linux.glow.settings.scene.stars = bintang

linux.glow.settings.sensitivity.heading = sensitivitas suara

linux.glow.settings.sensitivity.help = seberapa kuat latar merespons suara pelan.

linux.glow.settings.sensitivity.reset = atur ulang ke 3x

linux.glow.state.miclost = mikrofon terputus · beralih ke mengetik

linux.glow.state.micmissing = tidak ada mikrofon ditemukan · hanya mengetik

linux.glow.state.micselectedmissing = mikrofon yang dipilih tidak terhubung · hanya mengetik

linux.glow.state.micunavailable = mikrofon tidak tersedia · hanya mengetik

linux.glow.state.notready = glow belum siap di perangkat ini. glow masih perlu menyelesaikan penyiapan dari jurnal Anda.

linux.glow.state.notready.retry = coba lagi

linux.glow.state.openfailed = glow tidak dapat dibuka saat ini. coba lagi sebentar lagi.
linux.glow.state.nolock = glow tidak dapat dibuka: kunci layar tidak dapat diperiksa. lihat detail
linux.glow.state.nolock.details = detail untuk dukungan:
linux.glow.state.nolock.explain = glow hanya terbuka jika aplikasi dapat mengetahui apakah layar Anda terkunci, agar glow dapat tertutup saat Anda mengunci layar. aplikasi tidak dapat mengetahuinya di komputer ini. untuk bantuan, kunjungi { $url }.
linux.glow.state.nolock.notice = glow tidak dapat dibuka karena aplikasi tidak dapat mengetahui kapan layar Anda terkunci. buka aplikasi solstone dan pilih glow untuk melihat detailnya.

linux.glow.state.savefailed.generic = glow tidak dapat disimpan di perangkat ini. coba lagi sebentar lagi.

linux.glow.state.savefailed.storagefull = glow tidak dapat disimpan karena penyimpanan penuh. kosongkan ruang di perangkat ini lalu coba lagi.

linux.glow.state.sendconflict = glow tidak dapat ditambahkan ke jurnal Anda dan tetap di perangkat ini.

linux.home.addmoresub = komputer ini, jurnal Anda, impor

linux.home.allpausedcount = { $count ->
   *[other] dijeda ({ $display })
    }

linux.home.allrunningcount = { $count ->
   *[other] berjalan di latar belakang ({ $display })
    }

linux.home.discoverynotnow = jangan sekarang

linux.home.discoveryobsidianheading = ditemukan di komputer ini: Obsidian

linux.home.discoveryobsidianmany = { $count ->
   *[other] { $display } vault tersedia. pilih salah satu untuk memasukkan catatan ke jurnal Anda.
    }

linux.home.discoveryobsidianone = siapkan Obsidian untuk memasukkan catatan dari { $vault } ke jurnal Anda.

linux.home.discoveryturnon = siapkan

linux.home.pausedcount = { $count ->
   *[other] { $display } dijeda
    }

linux.home.runningcount = { $count ->
   *[other] { $display } berjalan di latar belakang
    }

linux.home.runningpausedpair = { $running }, { $paused }

linux.home.tile.a11y.hint = membuka petak ini

linux.home.tile.a11y.kind = petak

linux.home.tile.a11y.moved = dipindahkan ke posisi { $position } dari { $count }

linux.home.tile.menu.earlier = pindahkan ke depan

linux.home.tile.menu.later = pindahkan ke belakang

linux.home.tile.menu.unpin = keluarkan dari beranda

linux.home.tile.offline = terbuka saat terhubung

linux.home.tile.origin.agent = dibuat oleh { $agent }

linux.home.tile.origin.file = ditambahkan dari file

linux.home.tile.origin.record = dari @{ $handle }

linux.home.tile.origin.record.nohandle = petak publik

linux.import.allhistory = semua riwayat impor di jurnal Anda

linux.import.attention = perlu perhatian

linux.import.cancel.a11y = batalkan { $name }

linux.import.cannotconvert = perangkat ini tidak dapat mengonversi foto ini

linux.import.checkingdetail = memeriksa file lengkap

linux.import.checkingfile = memeriksa file

linux.import.delivered = sampai di jurnal Anda

linux.import.discovery.a11ydismiss = tutup { $name }

linux.import.discovery.a11yimport = impor { $name }

linux.import.discovery.a11yimportblogger = impor Blogger dari { $name }

linux.import.discovery.a11yimportkeep = impor Google Keep dari { $name }

linux.import.discovery.a11yimportkeepblogger = impor Google Keep dan Blogger dari { $name }

linux.import.discovery.a11yrecover = tampilkan { $name } lagi

linux.import.discovery.a11yreveal = tampilkan { $name } di Berkas

linux.import.discovery.actioncancel = batal

linux.import.discovery.actioncheckagain = periksa lagi

linux.import.discovery.actioncheckanother = periksa folder lain…

linux.import.discovery.actioncheckdefault = periksa { $folder }

linux.import.discovery.actionchecknow = periksa sekarang

linux.import.discovery.actionchooseanother = pilih folder lain…

linux.import.discovery.actionchoosefolder = pilih folder…

linux.import.discovery.actionchooselocal = pilih folder lokal…

linux.import.discovery.actionclose = tutup hasil

linux.import.discovery.actiondismiss = tutup

linux.import.discovery.actionimport = impor…

linux.import.discovery.actionimportblogger = impor Blogger…

linux.import.discovery.actionimportkeep = impor Google Keep…

linux.import.discovery.actionimportkeepblogger = impor Google Keep dan Blogger…

linux.import.discovery.actionreveal = tampilkan di Berkas

linux.import.discovery.actionshowagain = tampilkan lagi

linux.import.discovery.actionswitchrepeat = alihkan pemeriksaan berulang ke { $folder }

linux.import.discovery.actiontryagain = coba lagi

linux.import.discovery.actionturnoff = nonaktifkan

linux.import.discovery.alldismissed = semua saran dari pemeriksaan ini sudah ditutup.

linux.import.discovery.cancelled = pemeriksaan dibatalkan.

linux.import.discovery.checkedheader = { $folder } diperiksa · { $when }

linux.import.discovery.checkingdetail = membaca nama file dan daftar file ZIP lokal.

linux.import.discovery.checkingfolder = memeriksa { $folder }…

linux.import.discovery.confirmbtnentire = impor seluruh file

linux.import.discovery.confirmbtnfile = impor file

linux.import.discovery.confirmbtnleave = biarkan di sini

linux.import.discovery.confirmbtnsendentire = kirim seluruh file

linux.import.discovery.confirmdestination = tujuan

linux.import.discovery.confirmhealthsized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda menyimpannya selama satu jam agar Anda dapat melihat pratinjau dan mengonfirmasi sebelum menambahkan apa pun, lalu menghapus salinan yang diunggah secara otomatis setelah proses selesai.

linux.import.discovery.confirmhealthunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda menyimpannya selama satu jam agar Anda dapat melihat pratinjau dan mengonfirmasi sebelum menambahkan apa pun, lalu menghapus salinan yang diunggah secara otomatis setelah proses selesai.

linux.import.discovery.confirmmixedbloggersized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Blogger. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmmixedbloggerunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Blogger. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmmixedgeminisized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan aktivitas Gemini. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai, kecuali opsi simpan file asli diaktifkan untuk Gemini di jurnal Anda.

linux.import.discovery.confirmmixedgeminiunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan aktivitas Gemini. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai, kecuali opsi simpan file asli diaktifkan untuk Gemini di jurnal Anda.

linux.import.discovery.confirmmixedkeepbloggersized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Google Keep dan Blogger. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmmixedkeepbloggerunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Google Keep dan Blogger. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmmixedkeepsized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Google Keep. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmmixedkeepunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, meskipun impor ini hanya memasukkan Google Keep. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmregularautoremovesized = file { $size } ini masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmregularautoremoveunsized = file ini masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmregularkeepablesized = file { $size } ini masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai, kecuali opsi simpan file asli diaktifkan untuk format ini di jurnal Anda.

linux.import.discovery.confirmregularkeepableunsized = file ini masuk ke jurnal Anda untuk pemrosesan impor. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai, kecuali opsi simpan file asli diaktifkan untuk format ini di jurnal Anda.

linux.import.discovery.confirmwithphotosbloggersized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Blogger, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmwithphotosbloggerunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Blogger, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmwithphotoskeepbloggersized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep dan Blogger, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmwithphotoskeepbloggerunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep dan Blogger, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmwithphotoskeepsized = seluruh file { $size } masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.confirmwithphotoskeepunsized = seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep, tidak pernah memasukkan Google Foto. jurnal Anda memeriksanya dan menghapus salinan yang diunggah secara otomatis setelah impor selesai.

linux.import.discovery.defermark = konfirmasi tanda jurnal Anda sebelum memeriksa ekspor. Anda tetap dapat memilih file secara manual.

linux.import.discovery.deferoffline = jurnal Anda tidak dapat dijangkau saat ini, jadi aplikasi ini tidak dapat memastikan format ekspor mana yang didukung. pilih file secara manual, atau coba lagi setelah terhubung.

linux.import.discovery.deferunpaired = hubungkan jurnal untuk menemukan ekspor di sini. jurnal Anda memberi tahu aplikasi ini format mana yang didukung. Anda tetap dapat memilih file secara manual.

linux.import.discovery.deferunsupported = perbarui jurnal Anda untuk menemukan ekspor yang didukung di sini. Anda tetap dapat memilih file secara manual.

linux.import.discovery.detailsb1 = hanya memeriksa file yang langsung ada di dalam folder yang Anda pilih dan daftar file di dalam file ZIP lokal di sana.

linux.import.discovery.detailsb2 = tidak pernah membaca isi entri, mengekstrak arsip, atau mengirim nama file, jalur, atau kecocokan ke luar komputer ini.

linux.import.discovery.detailsb3 = melewati placeholder khusus cloud, unduhan aktif, file tersembunyi, tautan, serta arsip terenkripsi atau tidak dapat dibaca.

linux.import.discovery.detailsb4 = tetap terpisah dari folder sinkronisasi Anda; menonaktifkan pemeriksaan membiarkannya tidak tersentuh.

linux.import.discovery.detailstoggle = apa yang diperiksa

linux.import.discovery.dismissedtoggle = ditutup ({ $count })

linux.import.discovery.emptyclean = tidak ada ekspor yang didukung ditemukan di { $folder }.

linux.import.discovery.emptypartial = tidak ada ekspor yang didukung ditemukan di { $folder }, meskipun beberapa item tidak dapat diperiksa.

linux.import.discovery.heading = temukan ekspor

linux.import.discovery.issueaccess = aplikasi solstone tidak dapat membuka item ini. periksa izin folder atau pilih folder lain.

linux.import.discovery.issuechanged = item ini berubah sejak pemeriksaan terakhir. tinjau detail yang diperbarui lalu pilih lagi.

linux.import.discovery.issuefailed = tidak dapat menyiapkan item ini untuk diimpor. periksa lagi lalu coba sekali lagi.

linux.import.discovery.issuegone = item itu sudah tidak ada di { $folder }. periksa lagi untuk menyegarkan daftar.

linux.import.discovery.issueunavailable = jurnal Anda tidak dapat dikonfirmasi untuk impor ini. periksa koneksi jurnal Anda lalu coba lagi.

linux.import.discovery.kindblogger = kemungkinan ekspor Blogger

linux.import.discovery.kindchat = kemungkinan ekspor obrolan

linux.import.discovery.kindenex = kemungkinan ekspor Evernote

linux.import.discovery.kindgemini = kemungkinan ekspor aktivitas Gemini

linux.import.discovery.kindhealth = kemungkinan ekspor Apple Health

linux.import.discovery.kindjournal = kemungkinan ekspor Jurnal (Apple)

linux.import.discovery.kindkeep = kemungkinan ekspor Google Keep

linux.import.discovery.kindkeepblogger = kemungkinan ekspor Google Keep dan Blogger

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = ZIP campuran · memilih ini memasukkan seluruh file ke jurnal Anda untuk pemrosesan impor; jurnal Anda menghapus salinan yang diunggah setelah selesai kecuali opsi simpan file asli diaktifkan untuk Gemini.

linux.import.discovery.mixedcaveatphotosdualblogger = pemindaian foto bekerja di tempatnya tanpa menyalin seluruh file, dan hanya foto berkesan yang masuk. untuk mengimpor Blogger, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto, dan hanya Blogger yang masuk.

linux.import.discovery.mixedcaveatphotosdualkeep = pemindaian foto bekerja di tempatnya tanpa menyalin seluruh file, dan hanya foto berkesan yang masuk. untuk mengimpor Google Keep, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto, dan hanya Google Keep yang masuk.

linux.import.discovery.mixedcaveatphotosdualkeepblogger = pemindaian foto bekerja di tempatnya tanpa menyalin seluruh file, dan hanya foto berkesan yang masuk. untuk mengimpor Google Keep dan Blogger, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto, dan hanya Google Keep dan Blogger yang masuk.

linux.import.discovery.mixedcaveatphotosnotesblogger = ZIP campuran · jika Anda memilih ini, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Blogger, tidak pernah memasukkan Google Foto, dan jurnal Anda menghapus salinan yang diunggah setelah selesai.

linux.import.discovery.mixedcaveatphotosnoteskeep = ZIP campuran · jika Anda memilih ini, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep, tidak pernah memasukkan Google Foto, dan jurnal Anda menghapus salinan yang diunggah setelah selesai.

linux.import.discovery.mixedcaveatphotosnoteskeepblogger = ZIP campuran · jika Anda memilih ini, seluruh file masuk ke jurnal Anda untuk pemrosesan impor, termasuk Google Foto. impor ini hanya memasukkan Google Keep dan Blogger, tidak pernah memasukkan Google Foto, dan jurnal Anda menghapus salinan yang diunggah setelah selesai.

linux.import.discovery.mixedcaveattakeout = ZIP campuran · memilih ini memasukkan seluruh file ke jurnal Anda untuk pemrosesan impor; jurnal Anda menghapus salinan yang diunggah setelah selesai.

linux.import.discovery.onetimeaccess = aplikasi solstone tidak dapat membuka { $folder }. periksa izin folder, atau pilih folder lain.

linux.import.discovery.onetimecloudbody = coba folder lain di komputer ini, atau pilih sendiri file ekspornya.

linux.import.discovery.onetimecloudheadline = aplikasi solstone tidak dapat memeriksa { $folder }

linux.import.discovery.otherheader = pemeriksaan satu kali · { $folder }

linux.import.discovery.othersubnote = pemeriksaan berulang tetap di { $repeatfolder }.

linux.import.discovery.overlaponetime = { $folder } juga sedang disinkronkan di folder. pemeriksaan ekspor di sini terpisah dan tidak mengubah sinkronisasi di folder.

linux.import.discovery.overlaprepeat = { $folder } juga sedang disinkronkan di folder. pemeriksaan ekspor di sini terpisah; jika ini dinonaktifkan, sinkronisasinya di folder tetap berjalan.

linux.import.discovery.oversizechip = terlalu besar

linux.import.discovery.oversizedetailsized = { $size } · file ini melebihi batas impor { $limit }. jika layanan menyediakan ekspor yang lebih kecil, minta ekspor tersebut.

linux.import.discovery.oversizedetailunsized = file ini melebihi batas impor { $limit }. jika layanan menyediakan ekspor yang lebih kecil, minta ekspor tersebut.

linux.import.discovery.pausedaccessbody = saran sebelumnya disembunyikan. pulihkan akses atau pilih folder lain untuk melanjutkan pemeriksaan.

linux.import.discovery.pausedaccessheadline = pemeriksaan dijeda · aplikasi solstone tidak dapat mengakses { $folder }

linux.import.discovery.pausedcloudbody = coba folder lain di komputer ini, atau pilih sendiri file ekspor dari { $folder }.

linux.import.discovery.pausedcloudheadline = pemeriksaan dijeda · aplikasi solstone tidak dapat memeriksa { $folder }

linux.import.discovery.reasonblogger = daftar ZIP cocok dengan ekspor Blogger.

linux.import.discovery.reasonchat = daftar ZIP berisi conversations.json. jurnal Anda menentukan apakah itu ChatGPT atau Claude.

linux.import.discovery.reasonenex = file .enex.

linux.import.discovery.reasongemini = daftar ZIP cocok dengan ekspor aktivitas Gemini.

linux.import.discovery.reasonhealth = daftar ZIP cocok dengan ekspor Apple Health.

linux.import.discovery.reasonjournalfolder = folder cocok dengan tata letak ekspor Jurnal (Apple).

linux.import.discovery.reasonjournalzip = daftar ZIP cocok dengan ekspor Jurnal (Apple).

linux.import.discovery.reasonkeep = daftar ZIP cocok dengan ekspor Google Keep.

linux.import.discovery.reasonkeepblogger = daftar ZIP cocok dengan Google Keep dan Blogger.

linux.import.discovery.reasonmixedblogger = daftar ZIP cocok dengan Blogger bersama file lain.

linux.import.discovery.reasonmixedgemini = daftar ZIP cocok dengan aktivitas Gemini bersama file lain.

linux.import.discovery.reasonmixedkeep = daftar ZIP cocok dengan Google Keep bersama file lain.

linux.import.discovery.reasonmixedkeepblogger = daftar ZIP cocok dengan Google Keep dan Blogger bersama file lain.

linux.import.discovery.reasonphotosblogger = daftar ZIP cocok dengan Google Foto dan Blogger.

linux.import.discovery.reasonphotoskeep = daftar ZIP cocok dengan Google Foto dan Google Keep.

linux.import.discovery.reasonphotoskeepblogger = daftar ZIP cocok dengan Google Foto, Google Keep, dan Blogger.

linux.import.discovery.repeatactiveidle = memeriksa { $folder } secara otomatis

linux.import.discovery.repeatmeta = terakhir diperiksa { $when }

linux.import.discovery.repeatmetapartial = terakhir diperiksa { $when } · beberapa item dilewati

linux.import.discovery.repeatoptinempty = jika Anda meminta ekspor yang belum tiba, aplikasi solstone dapat memeriksa { $folder } lagi saat dimulai, saat komputer ini bangun, saat Anda membuka impor, dan sekitar setiap 15 menit selama aplikasi berjalan. pemeriksaan berulang juga memeriksa daftar file di dalam file ZIP lokal di sini, dan menampilkan jumlah pada impor saat ekspor baru tiba.

linux.import.discovery.repeatoptinenable = terus periksa { $folder }

linux.import.discovery.repeatoptinheading = terus periksa { $folder }?

linux.import.discovery.repeatoptinmatches = aplikasi solstone dapat memeriksa { $folder } lagi saat dimulai, saat komputer ini bangun, saat Anda membuka impor, dan sekitar setiap 15 menit selama aplikasi berjalan. pemeriksaan berulang juga memeriksa daftar file di dalam file ZIP lokal di sini. hasil dari pemeriksaan ini tetap seperti semula; hanya ekspor baru yang tiba nanti yang menampilkan jumlah pada impor.

linux.import.discovery.repeatoptinnotnow = jangan sekarang

linux.import.discovery.scopedefault = periksa { $folder } untuk mencari ekspor yang dapat diimpor jurnal Anda. pemeriksaan membaca nama file dan daftar file di dalam file ZIP lokal di sana, termasuk file ZIP yang tidak terkait; isi entri tetap tertutup, dan tidak ada yang masuk ke jurnal Anda sampai Anda memilih item.

linux.import.discovery.scopemanual = pilih folder lokal untuk mencari ekspor yang dapat diimpor jurnal Anda. pemeriksaan membaca nama file dan daftar file di dalam file ZIP lokal di sana, termasuk file ZIP yang tidak terkait; isi entri tetap tertutup, dan tidak ada yang masuk ke jurnal Anda sampai Anda memilih item.

linux.import.discovery.skippedbody = aplikasi solstone melewati placeholder cloud agar tidak ada yang diunduh dengan sendirinya, serta melewati unduhan aktif, tautan, item tersembunyi, file ZIP terenkripsi atau tidak dapat dibaca, arsip di atas batas daftar, dan item tersisa jika folder yang sangat besar mencapai batas pemeriksaan.

linux.import.discovery.skippedcounted = { $count ->
    *[other] { $count } item di { $folder } yang tidak dapat diperiksa telah dilewati.
}

linux.import.discovery.skippedlimit = beberapa item di { $folder } tidak dapat diperiksa.

linux.import.discovery.skippedtoggle = alasan beberapa item dilewati

linux.import.discovery.splitgap = { $count ->
   *[other] bagian { $missing } tidak ada di sini, dan jumlah total bagian tidak diketahui. aplikasi solstone tidak menggabungkan bagian secara otomatis.
}

linux.import.discovery.splitguidance = agar impor berjalan lancar, minta ekspor Google Takeout yang lebih kecil dengan hanya produk yang Anda inginkan.

linux.import.discovery.splitheading = { $count ->
   *[other] kemungkinan ekspor terbagi · { $count } bagian ditemukan
}

linux.import.discovery.splitunknown = { $count ->
   *[other] hanya bagian { $parts } yang ada di sini, dan jumlah total bagian tidak diketahui. aplikasi solstone tidak menggabungkan bagian secara otomatis.
}

linux.import.discovery.stopped = pemeriksaan { $folder } dihentikan, dan saran serta penutupan saran yang tersimpan sudah dibersihkan. impor yang sudah Anda pilih tidak terpengaruh.

linux.import.discovery.switchbody = pemeriksaan { $oldfolder } akan berhenti, dan penutupan saran yang tersimpan akan dibersihkan. impor yang sudah Anda pilih tidak terpengaruh.

linux.import.discovery.switchconfirm = ganti folder

linux.import.discovery.switchheading = alihkan pemeriksaan berulang ke { $newfolder }?

linux.import.discovery.switchkeep = pertahankan { $oldfolder }

linux.import.discovery.xdghome = tidak ada folder Unduhan terpisah yang diatur di komputer ini. aplikasi solstone tidak akan memeriksa seluruh folder home Anda; pilih folder tertentu.

linux.import.expired = kedaluwarsa

linux.import.explanation = aplikasi menambahkan file apa pun yang Anda pilih di sini atau lepaskan di jendela ini. jurnal Anda menentukan jenisnya.

linux.import.explanationnodrop = aplikasi ini menambahkan file apa pun yang Anda pilih di sini. jurnal Anda mengenali jenisnya.

linux.import.filecount = { $count ->
   *[other] { $count } file
    }

linux.import.filekind = jurnal Anda tidak dapat menerima jenis file ini

linux.import.filemissing = salinan di perangkat ini tidak ada

linux.import.filenotread = ini tidak dapat dibaca. tambahkan lagi

linux.import.filetoolarge = ukurannya lebih besar daripada yang diterima jurnal Anda

linux.import.fileunreadable = salinan di perangkat ini tidak dapat dibaca lagi. hapus salinan itu lalu pilih file lagi.

linux.import.held = tidak masuk ke jurnal Anda saat ini. masing-masing menyebutkan alasannya.

linux.import.integritymismatch = file tidak sampai dalam keadaan utuh. coba kirim lagi.

linux.import.inyourjournalrel = sudah sampai di jurnal Anda · { $when }

linux.import.journalrefusal = jurnal Anda tidak dapat menerima ini.

linux.import.moreimports = impor lainnya

linux.import.moreimportssub = panduan, opsi, dan riwayat impor di jurnal Anda

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = ruang di perangkat ini tidak cukup

linux.import.nospacejournal = ruang tidak cukup untuk file { $total } ini saat ini. kosongkan ruang di tempat jurnal Anda disimpan atau batalkan impor yang belum selesai, lalu coba lagi.

linux.import.nothingwassaved = tidak ada yang disimpan di perangkat ini.

linux.import.nothingyet = belum ada.

linux.import.pairagain = jurnal Anda berhenti menerima perangkat ini. impor menunggu di sini sampai Anda memasangkan perangkat ini lagi.

linux.import.paused = dijeda

linux.import.pauseddetail = dijeda pada { $sent } dari { $total }. berlanjut dari sini saat jurnal Anda siap.

linux.import.progressof = { $sent } dari { $total }

linux.import.progresspercent = { $sent } dari { $total } ({ $percent }%)

linux.import.progressqueued = { $count ->
   *[other] { $sent } dari { $total } · { $count } lainnya menunggu
    }

linux.import.readyinjournalcount = { $count ->
   *[other] { $count } siap di jurnal Anda
    }

linux.import.readytoreview = siap ditinjau

linux.import.recent.arrived.plain.a11y = { $name }, sudah sampai di jurnal Anda, { $when }.

linux.import.recent.complete = impor selesai

linux.import.recent.complete.a11y = { $name }, impor selesai, { $when }. buka di jurnal Anda.

linux.import.recent.complete.plain.a11y = { $name }, impor selesai, { $when }.

linux.import.recent.complete.rel = impor selesai · { $when }

linux.import.recent.failed = impor gagal

linux.import.recent.failed.a11y = { $name }, impor gagal, { $when }. buka di jurnal Anda.

linux.import.recent.failed.plain.a11y = { $name }, impor gagal, { $when }.

linux.import.recent.failed.rel = impor gagal · { $when }

linux.import.recentrow.a11y = { $name }, sudah sampai di jurnal Anda, { $when }. buka di jurnal Anda.

linux.import.remove.a11y = keluarkan { $name }

linux.import.removeerror = tidak dapat mengeluarkan ini. coba lagi.

linux.import.removereadytoreview = ini menghapus salinan di perangkat ini. salinan yang menunggu di jurnal Anda tetap di sana sampai Anda membuangnya atau salinan itu kedaluwarsa.

linux.import.resumingfrom = melanjutkan dari posisi { $sent } dari { $total }

linux.import.reviewcount = { $count ->
   *[other] { $count } siap ditinjau
    }

linux.import.reviewdetail = disimpan di jurnal Anda. pratinjau dan konfirmasi untuk memulai.

linux.import.reviewdetailhour = disimpan di jurnal Anda. tinjau dalam satu jam sebelum jurnal Anda menghapus salinan yang menunggu.

linux.import.reviewexpireddetail = salinan yang menunggu di jurnal Anda sudah kedaluwarsa. perangkat ini masih menyimpan file tersebut.

linux.import.reviewinjournal = tinjau di jurnal Anda

linux.import.reviewinjournal.a11y = tinjau { $name } di jurnal Anda

linux.import.saved = disimpan di perangkat ini: { $count }

linux.import.saving = menyimpan di perangkat ini: { $saved } dari { $total }

linux.import.sendagain = kirim ulang untuk ditinjau

linux.import.sendagain.a11y = kirim ulang { $name } untuk ditinjau

linux.import.sending = mengirim

linux.import.sendingellipsis = mengirim ke jurnal Anda…

linux.import.sendingtojournal = mengirim ke jurnal Anda.

linux.import.sizebytes = { $size } B

linux.import.sizegb = { $size } GB

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.stageddays = { $count ->
   *[other] { $display } hari siap ditinjau di jurnal Anda.
    }

linux.import.stagedfallback = siap ditinjau di jurnal Anda.

linux.import.stagedfile = { $file } siap ditinjau di jurnal Anda.

linux.import.stagedthoughts = { $count ->
   *[other] { $display } pemikiran siap ditinjau di jurnal Anda.
    }

linux.import.stagedthoughtsdays = { $thoughts ->
   *[other] { $thoughtsDisplay } pemikiran dalam { $days ->
       *[other] { $daysDisplay } hari
    } siap ditinjau di jurnal Anda.
}

linux.import.statusneedsyou = impor perlu perhatian Anda

linux.import.statusneedsyousub = buka impor untuk melihat alasannya.

linux.import.statusreadytoreview = { $count ->
   *[other] { $display } impor siap ditinjau
}

linux.import.statusreadytoreviewsub = buka impor untuk meninjau dan memulai.

linux.import.statusrow.a11y = impor, { $detail }.

linux.import.steperror = langkah ini tidak dapat diselesaikan. coba lagi.

linux.import.storeerror = tidak dapat membaca impor di komputer ini. tidak ada yang dihapus.

linux.import.tile.a11y = impor, { $state }. { $detail }.

linux.import.tilediscovery = { $count ->
   *[other] { $count } kemungkinan ekspor
}

linux.import.tilediscoverya11y = { $count ->
   *[other] impor, { $count } kemungkinan ekspor
}

linux.import.trynow.a11y = coba { $name } sekarang

linux.import.uploadexpired = jurnal Anda tidak lagi menyimpan impor yang belum selesai ini. coba lagi untuk mulai dari awal.

linux.import.waitforjournal = impor menunggu di perangkat ini sampai Anda menghubungkan jurnal.

linux.import.waitformark = impor menunggu sampai Anda mengonfirmasi tanda jurnal Anda.

linux.import.waitforupdate = impor menunggu sampai jurnal Anda diperbarui.

linux.import.waiting = menunggu

linux.import.waitingcount = { $count ->
   *[other] { $count } menunggu
    }

linux.import.waitingdetail = menunggu dikirim ke jurnal Anda

linux.import.waitingforjournal = menunggu dikirim ke jurnal Anda.

linux.import.waitingforjournalshort = menunggu jurnal Anda

linux.import.waitingforyourreview = menunggu tinjauan Anda

linux.import.waitingreconnect = menunggu jurnal Anda terhubung kembali.

linux.journalmark.journal = jurnal: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = jurnal: jurnal Anda

linux.journalmark.journalnotpaired = jurnal: belum dipasangkan

linux.journalmark.journalsmarkunavailableright = tanda jurnal Anda: tidak tersedia saat ini

linux.journalmark.markwordsyougavedon = kata tanda yang Anda berikan tidak cocok dengan tanda jurnal, jadi komputer ini tidak dipasangkan. periksa katanya, dapatkan tautan pemasangan baru dari jurnal Anda, lalu pasangkan lagi.

linux.journalmark.markwordsyougavedon2 = kata tanda yang Anda berikan tidak cocok dengan tanda jurnal.

linux.journalmark.notchangedcurrentpairingstays = tidak diubah. pemasangan Anda saat ini tetap digunakan. tidak satu pun yang disimpan komputer ini masuk ke jurnal tersebut melalui tautan ini.

linux.journalmark.notpairedgetfreshpairing = belum dipasangkan. dapatkan tautan pemasangan baru dari jurnal Anda dan pasangkan komputer ini.

linux.journalmark.pairingcancelledcurrentpairingstays = pemasangan dibatalkan. pemasangan Anda saat ini tetap digunakan.

linux.journalmark.pairingcancelledgetfreshpairing = pemasangan dibatalkan. dapatkan tautan pemasangan baru dari jurnal Anda dan pasangkan lagi saat Anda siap.

linux.journalmark.pastepairinglinkfromjournal = tempel tautan pemasangan dari jurnal Anda, lalu tekan enter:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = penyiapan gagal: tautan pemasangan tidak valid.

linux.journalmark.yousaidthismarkdoesn = Anda menyatakan tanda ini tidak cocok dengan yang ditampilkan jurnal Anda, jadi komputer ini tidak dipasangkan. Anda mungkin menempel tautan yang salah, atau ada yang tidak beres. dapatkan tautan pemasangan baru dari jurnal Anda dan pasangkan lagi, atau kirim email ke { $literal1 } dan kami akan membantu.

linux.metadata.autostartcomment = aplikasi solstone menerima apa yang Anda bagikan dengannya, dan semuanya masuk ke jurnal Anda

linux.metadata.autostartname = aplikasi solstone

linux.metadata.gnomedescription = helper aktivitas desktop untuk { $command }

linux.metadata.gnomename = helper aktivitas solstone

linux.metadata.kwindescription = helper aktivitas KWin untuk { $command }

linux.metadata.kwinname = helper aktivitas solstone

linux.metadata.name = solstone

linux.metadata.packagedescription = aplikasi solstone untuk linux. aplikasi ini menerima layar dan audio yang Anda bagikan dengannya, dan semuanya masuk ke jurnal Anda.

linux.metadata.packagesummary = aplikasi solstone untuk linux: apa yang Anda bagikan masuk ke jurnal Anda

linux.metadata.service = aplikasi solstone untuk linux

linux.notification.copied = disalin

linux.notification.screenelementsmissing = penerimaan layar tidak dapat dimulai: { $literal1 } tidak memiliki { $elements }. instal plugin { $literal1 } { $literal2 }, good, dan base dengan pengelola paket Anda, lalu pilih coba lagi di halaman layar.

linux.notification.screenelementsmissingx11 = penerimaan layar tidak dapat dimulai: { $literal1 } tidak memiliki { $elements }. instal plugin { $literal1 } good dan base dengan pengelola paket Anda, lalu pilih coba lagi di halaman layar.

linux.pair.abandon = mulai ulang pemasangan?

linux.pair.abandonbody = memulai ulang akan menghapus pemasangan yang belum selesai ini di sini. Anda perlu tautan baru dari jurnal Anda.

linux.pair.alreadypaired = komputer ini sudah dipasangkan. pemasangan Anda saat ini tidak berubah.

linux.pair.cancel = batal

linux.pair.checking = memeriksa koneksi…

linux.pair.cleared = pemasangan yang belum selesai di komputer ini sudah dibersihkan. dapatkan tautan pemasangan baru dari jurnal Anda.

linux.pair.compare = bandingkan kedua gambar, warna dan sudutnya, serta kedua kata dengan tanda di tampilan jaringan jurnal Anda.

linux.pair.connected = terhubung ke jurnal Anda

linux.pair.continue = lanjutkan

linux.pair.details = tanda lengkap

linux.pair.disconnect = putuskan koneksi komputer ini

linux.pair.disconnectbody = yang sudah sampai di jurnal Anda tetap di sana. tidak ada lagi dari komputer ini yang masuk ke jurnal Anda, dan apa pun yang masih menunggu akan masuk ke jurnal yang Anda pasangkan berikutnya. jurnal Anda mungkin masih mencantumkan komputer ini sampai Anda mengeluarkannya di sana.

linux.pair.disconnectfailed = tidak dapat menyelesaikan pemutusan koneksi komputer ini. mulai ulang aplikasi solstone dan periksa pemasangan Anda.

linux.pair.disconnectfirst = komputer ini sudah dipasangkan. putuskan koneksi komputer ini terlebih dahulu untuk memasangkan jurnal baru. pemasangan Anda saat ini tidak berubah.

linux.pair.disconnecttitle = putuskan koneksi komputer ini?

linux.pair.ended = pemasangan ini sudah berakhir

linux.pair.endedbody = perangkat ini memerlukan pemasangan baru untuk terhubung ke jurnal Anda.

linux.pair.incompatible = komputer ini sudah memiliki pemasangan tersimpan yang tidak dapat diganti di sini. pemasangan Anda saat ini tidak berubah.

linux.pair.incomplete = tanda memerlukan kedua warna, gambar, dan sudut, lalu kedua kata.

linux.pair.insecurerelay = tautan ini menggunakan alamat relai tanpa HTTPS. dapatkan tautan pemasangan baru dari jurnal Anda.

linux.pair.intact = pemasangan Anda saat ini tidak berubah.

linux.pair.interrupted = pemasangan berhenti sebelum Anda dapat memeriksa tanda. buka tautan baru dari jurnal Anda.

linux.pair.invalid = tautan pemasangan ini tidak akan berfungsi. dapatkan tautan baru dari jurnal Anda.

linux.pair.keep = pertahankan upaya ini

linux.pair.keeppaired = tetap dipasangkan

linux.pair.link = gunakan tautan baru

linux.pair.local = pasangkan dengan jurnal di komputer ini?

linux.pair.localcheck = periksa tanda di tampilan jaringan jurnal Anda sebelum memasangkan.

linux.pair.localfail = tidak dapat memverifikasi jurnal di komputer ini. buka jurnal Anda dengan akun komputer yang sama lalu coba lagi.

linux.pair.localmismatch = jurnal di komputer ini tidak cocok dengan tautan pemasangan. mulai lagi dari jurnal Anda.

linux.pair.mismatch = tanda tidak cocok. dapatkan tautan pemasangan baru dari jurnal Anda.

linux.pair.nothingtoclear = tidak ada pemasangan yang belum selesai untuk dibersihkan.

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = satu langkah lagi: periksa tanda jurnal Anda.{ $ws1 }{ $ws2 }tanda jurnal Anda: { $spoken }{ $ws1 }{ $ws1 }jurnal Anda menampilkan tanda yang sama ini di tampilan jaringannya. keduanya harus cocok persis.{ $ws1 }cocok dengan jurnal Anda? ketik { $literal3 } atau { $literal4 }:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = satu langkah lagi: periksa tanda jurnal Anda.{ $ws1 }{ $ws2 }tanda jurnal Anda: tidak tersedia saat ini{ $ws1 }{ $ws1 }tidak dapat memverifikasi.{ $ws1 }komputer ini tidak dapat menentukan tanda jurnal Anda, jadi tidak ada yang dapat dibandingkan. { $literal3 } hanya jika Anda yakin tautan itu berasal dari jurnal Anda.{ $ws1 }ketik { $literal3 } untuk tetap memasangkan, atau { $literal4 } untuk berhenti:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = pemasangan dibatalkan. tidak satu pun yang disimpan komputer ini masuk ke jurnal tersebut melalui tautan ini. dapatkan tautan pemasangan baru dari jurnal Anda dan jalankan penyiapan lagi saat Anda siap.

linux.pair.pending = progres Anda ada di perangkat ini. coba lagi untuk menyelesaikan pemasangan.

linux.pair.restart = mulai ulang pemasangan

linux.pair.retained = pemasangan Anda masih ada di perangkat ini. pastikan jurnal Anda berjalan, lalu coba lagi.

linux.pair.stopapp = hentikan aplikasi solstone sebelum menjalankan perintah ini, lalu mulai lagi setelahnya.

linux.pair.storage = tidak dapat membaca atau menyimpan detail pemasangan di komputer ini.

linux.pair.terminal = masukkan tanda lengkap dari tampilan jaringan jurnal Anda. Anda dapat mengetik hanya kata dan angkanya secara berurutan, dengan spasi di antaranya.

linux.pair.themarkwordsyougavedontmatchthejournalsma = kata tanda yang Anda berikan tidak cocok dengan tanda jurnal, jadi komputer ini tidak dipasangkan, dan tidak satu pun yang disimpannya masuk ke jurnal tersebut melalui tautan ini. periksa katanya, dapatkan tautan pemasangan baru dari jurnal Anda, lalu jalankan penyiapan lagi.

linux.pair.thiscomputercouldntworkoutthejournalsmarks = komputer ini tidak dapat menentukan tanda jurnal, jadi kata yang Anda berikan tidak dapat dicocokkan. komputer ini tidak dipasangkan, dan tidak satu pun yang disimpannya masuk ke jurnal tersebut melalui tautan ini. dapatkan tautan pemasangan baru dari jurnal Anda dan jalankan penyiapan di terminal untuk memutuskan sendiri.

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = komputer ini tidak dapat menentukan tanda jurnal, jadi kata yang Anda berikan tidak dapat dicocokkan. menunggu Anda mengonfirmasi tanda jurnal Anda. yang sedang menunggu tidak akan masuk ke jurnal Anda sampai Anda melakukannya. jalankan { $literal1 } di terminal untuk memutuskan sendiri.

linux.pair.unfinished = pemasangan belum dikonfirmasi

linux.pair.unknown = tidak dapat memverifikasi koneksi

linux.pair.unreadable = tidak dapat menampilkan tanda jurnal Anda. coba lagi sebelum memasangkan.

linux.pair.whenyourereadyrunsolstonelinuxconfirm = saat Anda siap, jalankan: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = Anda menyatakan tanda ini tidak cocok dengan yang ditampilkan jurnal Anda, jadi komputer ini tidak dipasangkan, dan tidak satu pun yang disimpannya masuk ke jurnal tersebut melalui tautan ini. Anda mungkin menempel tautan yang salah, atau ada yang tidak beres. dapatkan tautan pemasangan baru dari jurnal Anda dan jalankan penyiapan lagi, atau kirim email ke { $literal1 } dan kami akan membantu.

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = tidak dapat terhubung ke desktop untuk memeriksa apa yang diperlukannya

linux.panel.couldnotreachthesolstoneappx = tidak dapat terhubung ke aplikasi solstone: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = tidak dapat terhubung ke desktop ini untuk mengetahui apa yang diperlukannya.

linux.panel.donethepaneliconisinyourpanelnow = selesai. ikon panel sudah ada di panel Anda sekarang.

linux.panel.dontaskagain = jangan tanya lagi

linux.panel.erroractivityhelperassetsdirectorynotfound = kesalahan: direktori aset helper aktivitas tidak ditemukan

linux.panel.errorfailedtocopygnomeactivityhelperx = kesalahan: gagal menyalin helper aktivitas { $literal1 }: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = kesalahan: gagal menyalin helper aktivitas { $literal1 }: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = kesalahan: tidak ada aset helper aktivitas di { $source }

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 } memberi jawaban yang tidak kami kenali: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 } menginstal ekstensi tetapi tidak dapat mengaktifkannya

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 } diatur agar tidak memuat ekstensi, jadi ikon panel tidak dapat kembali dengan cara ini

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = { $literal1 } memerlukan satu ekstensi sebelum ikon panel dapat muncul. jeda dan lanjutkan ada di ikon itu.

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 } menerima ekstensi tetapi ikon panel belum muncul. jalankan { $literal2 } doctor untuk melihat sampai mana prosesnya.

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 } menerima ekstensi tetapi ikon panel belum muncul. tunggu sebentar, lalu jalankan: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 } akan meminta Anda mengonfirmasi. terima untuk menambahkan ekstensi ikon panel.

linux.panel.gnomewouldnotturntheextensionon = { $literal1 } tidak mau mengaktifkan ekstensi

linux.panel.installedactivityhelperassetstouserdatadirect = aset helper aktivitas sudah diinstal ke direktori data pengguna.

linux.panel.logoutandbackinthenrunthisagain = keluar dari sesi lalu masuk lagi, lalu jalankan ini lagi.

linux.panel.nochangeyoucanrunthisagainanytime = tidak ada perubahan. Anda dapat menjalankannya lagi kapan saja.

linux.panel.noinstalledappindicatorextensiontoturnon = tidak ada ekstensi AppIndicator terinstal yang dapat diaktifkan

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = catatan: Anda harus mengaktifkan ekstensi atau skrip secara eksplisit di sesi desktop Anda.

linux.panel.nothingherecansetupapanelicononthisdesktop = tidak ada apa pun di sini yang dapat menyiapkan ikon panel di desktop ini.

linux.panel.nothingtodo = tidak ada yang perlu dilakukan.

linux.panel.nothingtosetuphere = tidak ada yang perlu disiapkan di sini.

linux.panel.notnow = jangan sekarang

linux.panel.notrunning = aplikasi solstone tidak berjalan, jadi tidak ada yang dapat dijeda atau dilanjutkan.

linux.panel.pausedforminutes = { $count ->
   *[other] dijeda selama { $count } menit. jalankan { $literal1 } resume untuk mengakhirinya lebih cepat.
    }

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = dijeda. jalankan { $literal1 } resume saat Anda ingin mengaktifkannya lagi.

linux.panel.setitup = siapkan

linux.panel.solstoneapp = aplikasi solstone

linux.panel.thedownloadedextensioncouldnotbeunpacked = ekstensi yang diunduh tidak dapat diekstrak

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = ekstensi tidak dapat diunduh; periksa koneksi jaringan

linux.panel.thegnomeextensionisalreadyonifthepanelicon = ekstensi { $literal1 } sudah aktif. jika ikon panel masih tidak ada, keluar dari sesi lalu masuk lagi.

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = ekstensi { $literal1 } sudah terinstal tetapi nonaktif. mengaktifkannya sekarang.

linux.panel.thepaneliconextensionisinstalledbutgnomehas = ekstensi ikon panel sudah terinstal, tetapi { $literal1 } belum mengenalinya.

linux.panel.thepaneliconextensionisinstalledlogoutandba = ekstensi ikon panel sudah terinstal. keluar dari sesi lalu masuk lagi, lalu jalankan { $literal1 } lagi.

linux.panel.thepaneliconisalreadyavailableonthisdesktop = ikon panel sudah tersedia di desktop ini.

linux.panel.thepaneliconisnotsetupx = ikon panel belum disiapkan: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = ikon panel sudah siap. jeda dan lanjutkan ada di panel sekarang.

linux.panel.thesolstoneappisnotrunningsothereisnothing = aplikasi solstone tidak berjalan, jadi tidak ada yang dapat dijeda atau dilanjutkan.

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = desktop ini tidak mengizinkan instalasi ekstensi

linux.panelicon.resumed = dilanjutkan.

linux.pill.syncingcount = { $count ->
   *[other] { $count } sedang disinkronkan
    }

linux.pill.syncinglinger = menyinkronkan

linux.pill.waitingcount = { $count ->
   *[other] { $count } menunggu
    }

linux.pill.waitingunconfirmed = menunggu sinkronisasi

linux.screenshots.bringcount = { $count ->
   *[other] masukkan { $formatted } tangkapan layar
}

linux.screenshots.missinggeneric = folder tangkapan layar sudah tidak ada di komputer ini.

linux.screenshots.refusedcount = { $count ->
   *[other] { $formatted } tangkapan layar tidak dapat masuk, jadi tetap di folder.
}

linux.screenshots.total = { $count ->
   *[other] { $formatted } tangkapan layar
}

linux.screenshots.unreadable = tidak dapat membaca { $folder }.

linux.screenshots.unreadablecount = { $count ->
   *[other] tidak dapat membaca { $formatted } tangkapan layar.
}

linux.screenshots.unreadablegeneric = tidak dapat membaca folder tangkapan layar.

linux.service.currentexecutablehasnoparentdirectory = file executable saat ini tidak memiliki direktori induk

linux.service.errorremovingxx = Kesalahan saat menghapus { $value1 }: { $error }

linux.service.errorwritingservicefilesx = Kesalahan saat menulis file layanan: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = HOME tidak disetel; tidak dapat menemukan file layanan pengguna

linux.service.invalidservicepid = PID layanan tidak valid

linux.service.keepsrunningafterlogout = aplikasi solstone tetap berjalan setelah Anda keluar dari sesi, dan ikut mulai saat komputer ini dinyalakan. untuk itu, aplikasi mengaktifkan lingering bagi akun Anda, sehingga layanan latar belakang Anda yang lain juga tetap berjalan. untuk menonaktifkan lingering: { $literal1 }

linux.service.loginstartunchanged = tidak dapat mengubah pengaturan buka saat masuk.

linux.service.removed = { $value1 } dihapus

linux.service.servicepidunavailable = PID layanan tidak tersedia

linux.service.servicerestartfailedx = Layanan gagal dimulai ulang: { $error }

linux.service.stopsafterlogout = aplikasi solstone berhenti saat Anda keluar dari sesi di komputer ini, dan setelah komputer dimulai ulang, aplikasi tetap nonaktif sampai Anda masuk ke sesi. agar tetap berjalan: { $literal1 }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = systemctl tidak dapat memulai ulang { $literal1 }.service:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = systemctl tidak ditemukan

linux.service.systemctlstopfailed = systemctl stop gagal

linux.service.warningcouldnotremoveerror = Peringatan: tidak dapat menghapus { $value1 }: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = Peringatan: tidak dapat menghapus semua pendaftaran browser: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = Peringatan: tidak dapat menulis semua pendaftaran browser: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = Peringatan: systemctl enable --now gagal; jalankan '{ $literal1 }' untuk memeriksa kesalahan

linux.service.warningsystemctlenablenowfailedxrunsystemctl = Peringatan: systemctl enable --now gagal: { $error }; jalankan '{ $literal1 }' setelah systemd tersedia

linux.service.warningsystemctlstartfailedrunsystemctluserst = Peringatan: systemctl start gagal; jalankan '{ $literal1 }' untuk memeriksa kesalahan

linux.service.warningsystemctlstartfailedxrunsystemctluser = Peringatan: systemctl start gagal: { $error }; jalankan '{ $literal1 }' setelah systemd tersedia

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = Peringatan: systemctl { $operation } gagal; jalankan '{ $literal1 } { $operation }' untuk memeriksa kesalahan

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = Peringatan: systemctl { $operation } gagal: { $error }; jalankan '{ $literal1 } { $operation }' setelah systemd tersedia

linux.service.wrotex = { $value1 } ditulis

linux.shared.cli.versionlastknown = { $value1 } (terakhir diketahui)

linux.shared.copy.connected = terhubung

linux.shared.copy.status = status

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = jurnal Anda menampilkan tanda yang sama ini di tampilan jaringannya. keduanya harus cocok persis.

linux.shared.health.unknown = tidak diketahui

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = confirm tidak dapat menanyakan tanda jurnal Anda di sini. jalankan perintah ini di terminal, atau berikan dua kata tanda dengan --mark "kata kata".

linux.shared.pair.couldntverify = tidak dapat memverifikasi.

linux.shared.pair.doesthismatchyourjournaltypeyesorno = cocok dengan jurnal Anda? ketik { $literal1 } atau { $literal2 }:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = berikan dua kata tanda jurnal Anda, seperti { $literal1 }.

linux.shared.pair.notpaired = belum dipasangkan.

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = setup tidak dapat menanyakan tanda jurnal Anda di sini. jalankan perintah ini di terminal, atau berikan dua kata tanda dengan --mark "kata kata".

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = dua kata dari tanda yang ditampilkan tampilan jaringan jurnal Anda. diperlukan saat tidak ada terminal untuk bertanya kepada Anda.

linux.shared.pair.typecontinuetopairanywayorcanceltostop = ketik { $literal1 } untuk tetap memasangkan, atau { $literal2 } untuk berhenti:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = menunggu Anda mengonfirmasi tanda jurnal Anda. yang sedang menunggu tidak akan masuk ke jurnal Anda sampai Anda melakukannya.

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = tanda jurnal Anda sudah dikonfirmasi. tidak ada yang perlu dilakukan.

linux.shared.tray.offline = offline

linux.sharedsources.also = juga di

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = dari { $count } perangkat lain

linux.sharedsources.one = dari perangkat lain

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = aktivitas layar masih aktif.

linux.shell.afternoon = selamat siang

linux.shell.amountsince = { $total }, sejak { $date }

linux.shell.attention = perlu perhatian

linux.shell.browserroomfull = tidak ada ruang untuk halaman browser tambahan saat ini.

linux.shell.browserunavailable = halaman browser tidak dapat dimulai saat ini.

linux.shell.checking = memeriksa…

linux.shell.evening = selamat malam

linux.shell.hourcount = { $count ->
   *[other] { $display } jam
}

linux.shell.hoursago = { $count ->
   *[other] { $display } jam yang lalu
}

linux.shell.intakeunreadable = catatan tentang seberapa banyak yang sudah diterima tidak dapat dibaca.

linux.shell.itemcount = { $count ->
   *[other] { $display } item
}

linux.shell.lessthanminute = kurang dari satu menit

linux.shell.lessthanminuteleft = dijeda, tersisa kurang dari satu menit

linux.shell.minutecount = { $count ->
   *[other] { $display } menit
}

linux.shell.minutesago = { $minutes } mnt yang lalu

linux.shell.month.april = April

linux.shell.month.august = Agustus

linux.shell.month.december = Desember

linux.shell.month.february = Februari

linux.shell.month.january = Januari

linux.shell.month.july = Juli

linux.shell.month.june = Juni

linux.shell.month.march = Maret

linux.shell.month.may = Mei

linux.shell.month.november = November

linux.shell.month.october = Oktober

linux.shell.month.september = September

linux.shell.monthday = { $day } { $month }

linux.shell.monthdayyear = { $day } { $month } { $year }

linux.shell.morning = selamat pagi

linux.shell.notecount = { $count ->
   *[other] { $display } catatan
}

linux.shell.pagecount = { $count ->
   *[other] { $display } halaman
}

linux.shell.pauseminutesleft = { $count ->
   *[other] dijeda, tersisa { $count } mnt
    }

linux.shell.readytosetup = siap diatur

linux.shell.screenactivityfailed = tidak dapat menyimpan aktivitas desktop.

linux.shell.screenmissingplugin = plugin { $literal1 } tidak ada.

linux.shell.screensharingnotallowed = berbagi layar tidak diizinkan.

linux.shell.screenshotcount = { $count ->
   *[other] { $display } tangkapan layar
}

linux.shell.screenstartfailed = penerimaan layar tidak dapat dimulai.

linux.shell.settingup = menyiapkan

linux.shell.terminalrestarting = penerimaan terminal tidak dapat terus berjalan.

linux.shell.terminaltmuxmissing = tidak dapat menemukan { $literal1 }.

linux.shell.terminalunavailable = sesi terminal tidak dapat dimulai saat ini.

linux.shell.terminalwaitinglegacy = solstone for { $literal1 } masih terinstal.

linux.shell.tileneedsattention = { $source } perlu perhatian

linux.shell.untilresume = dijeda sampai Anda melanjutkan

linux.shell.withactivity = dengan aktivitas layar

linux.shell.withaudio = dengan audio

linux.shell.withaudioactivity = dengan audio dan aktivitas

linux.shell.yesterday = kemarin

linux.state.stoppedbyanerrorrestarting = berhenti karena kesalahan, memulai ulang

linux.state.terminalisoff = terminal nonaktif

linux.state.terminalrunning = berjalan

linux.state.tmuxnotfound = { $literal1 } tidak ditemukan

linux.state.waitingsolstonefortmuxisstillinstalled = menunggu: solstone for { $literal1 } masih terinstal. aktifkan terminal di aplikasi, atau jalankan `{ $literal2 } terminal on`, untuk memindahkannya

linux.status.browsernobrowserconnected = browser: tidak ada browser terhubung

linux.status.browserthesolstoneappisnotrunning = browser: aplikasi solstone tidak berjalan

linux.status.heldoldestdays = { $count ->
   *[other] terlama { $count } hr
    }

linux.status.heldsegments = { $count ->
   *[other] Ditahan: { $count } segmen tidak dikirim
    }

linux.status.heldsummary = { $held }, { $oldest }

linux.status.pausedsononewpagesaretaken = { $ws1 }dijeda, jadi tidak ada halaman baru yang diterima

linux.status.theroomforbrowserpagesonthis = { $ws1 }ruang untuk halaman browser di komputer ini penuh, jadi tidak ada halaman baru yang diterima sampai sebagian masuk ke jurnal Anda

linux.sync.checkingjournal = memeriksa jurnal...

linux.sync.checkingx = memeriksa { $day }...

linux.sync.probefailednextinxs = { $count ->
   *[other] uji koneksi gagal, berikutnya dalam { $count } detik
}

linux.sync.probingjournal = menguji koneksi ke jurnal...

linux.sync.syncing = menyinkronkan...

linux.sync.uploadingx = mengunggah { $segment-key }

linux.sync.xsuntilprobe = { $count ->
   *[other] { $count } detik hingga uji koneksi
}

linux.synchealth.ifyourecentlyresetjournal = jika Anda baru saja mengatur ulang jurnal Anda, pasangkan perangkat ini lagi.

linux.synchealth.thisislesscertainthan = ini kurang pasti dibandingkan koneksi langsung.

linux.technical.heldnote = item yang ditahan di komputer ini tidak dapat dikirim atau diselesaikan. aplikasi mencoba ulang item yang ditolak dengan sendirinya. hapus item di sini hanya jika Anda tidak ingin menyimpannya.

linux.technical.removeconfirm = hapus item yang ditahan ini dari komputer ini? tindakan ini tidak dapat diurungkan.

linux.technical.removefailed = tidak dapat menghapus item itu saat ini. coba lagi sebentar lagi.

linux.technical.removing = menghapus…

linux.terminal.control.bringold = memindahkan yang menunggu

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation } aplikasi solstone tidak berjalan; ini berlaku saat aplikasi dimulai.

linux.terminal.control.couldnotmovesolstonetmux = tidak dapat memindahkan solstone for { $literal1 } ke sini: { $error }

linux.terminal.control.couldnotreachsolstoneapp = tidak dapat terhubung ke aplikasi solstone: { $error }

linux.terminal.control.couldnotrecordmoveyet = belum dapat mencatat pemindahan: { $error }

linux.terminal.control.couldnotsavethaterror = tidak dapat menyimpannya: { $error }

linux.terminal.control.couldntusefolder = { $ws1 }tidak dapat menggunakan { $folder }: ada yang tidak dapat dibaca di dalamnya

linux.terminal.control.finishing = menyelesaikan

linux.terminal.control.ignoredsettingkey = { $ws1 }pengaturan diabaikan: { $key }

linux.terminal.control.isoff = terminal nonaktif.

linux.terminal.control.ison = terminal aktif.

linux.terminal.control.morethanoneoldpairing = { $ws1 }lebih dari satu pemasangan lama: { $value1 }

linux.terminal.control.moving = memindahkan solstone for tmux ke sini.

linux.terminal.control.movingsolstonetmuxneedsok = memindahkan solstone for { $literal1 } memerlukan persetujuan Anda. jalankan ini di terminal, atau tambahkan --yes ke `terminal adopt-{ $literal1 }`.

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }memindahkan solstone for { $literal2 } ke sini: { $phase }

linux.terminal.control.newterminalhistory = { $ws1 }riwayat terminal baru mulai dari sini, dan yang sudah ada di jurnal Anda tetap ada

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }riwayat terminal baru mulai dari sini, dan yang sudah ada di jurnal Anda tetap ada ({ $reason })

linux.terminal.control.nosolstonetmuxmove = tidak ada solstone for { $literal1 } untuk dipindahkan.

linux.terminal.control.oldsegmentsheldcount = { $count ->
   *[other] { $ws1 }{ $count } segmen lama ditahan
    }

linux.terminal.control.problem = { $ws1 }masalah: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = catatan pemindahan solstone for { $literal1 } tidak dapat dibaca: { $value1 }. silakan hubungi dukungan, dan jangan hapus catatan itu.

linux.terminal.control.screenaudiorestartappafter = layar dan audio: mulai ulang aplikasi setelah Anda masuk ke sesi desktop di sini

linux.terminal.control.screenisoff = layar, audio, dan aktivitas desktop nonaktif.

linux.terminal.control.screenison = layar, audio, dan aktivitas desktop aktif.

linux.terminal.control.screenoffstatus = layar, audio, dan aktivitas desktop: nonaktif

linux.terminal.control.segmentsheldcount = { $count ->
   *[other] { $ws1 }{ $count } segmen ditahan
    }

linux.terminal.control.segmentsunfinishedcount = { $count ->
   *[other] { $ws1 }{ $count } segmen belum selesai menunggu terminal dijalankan lagi
    }

linux.terminal.control.segmentswaitingcount = { $count ->
   *[other] { $ws1 }{ $count } segmen menunggu diunggah
    }

linux.terminal.control.solstoneappdidnotanswer = aplikasi solstone tidak menjawab tepat waktu; coba lagi sebentar lagi

linux.terminal.control.solstoneappdidnotanswer2 = aplikasi solstone tidak menjawab, jadi tidak ada yang berubah; coba lagi sebentar lagi.

linux.terminal.control.solstoneappisstartingtry = aplikasi solstone sedang dimulai; coba lagi sebentar lagi.

linux.terminal.control.solstoneappisstillmoving = aplikasi solstone masih memindahkan solstone for { $literal1 } ke sini; ini selesai dengan sendirinya.

linux.terminal.control.solstoneappneedsrestartingbefore = aplikasi solstone perlu dimulai ulang sebelum dapat memindahkan solstone for { $literal1 } ke sini.

linux.terminal.control.solstonetmuxhasalreadymoved = solstone for { $literal1 } sudah dipindahkan.

linux.terminal.control.solstonetmuxhasmoved = solstone for { $literal1 } sudah dipindahkan.

linux.terminal.control.solstonetmuxhasmovedsolstone = solstone for { $literal1 } sudah dipindahkan. aplikasi solstone menyelesaikan sisanya saat dimulai.

linux.terminal.control.solstonetmuxisstillinstalled = solstone for { $literal1 } masih terinstal di komputer ini, jadi terminal tetap nonaktif untuk sementara

linux.terminal.control.stopold = menghentikan aplikasi lama

linux.terminal.control.thismovessolstonetmuxinto = ini memindahkan solstone for { $literal1 } ke aplikasi ini, dan aplikasi itu berhenti untuk selamanya. apa yang masih menunggu di sana akan masuk ke jurnal Anda melalui aplikasi ini, dan apa pun yang tidak dapat masuk tetap berada di komputer ini. jika aplikasi ini belum dipasangkan, aplikasi ini dipasangkan dengan jurnal yang digunakan solstone for { $literal1 }. pindahkan sekarang? [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.tmuxsegmentscount = { $count ->
   *[other] { $ws1 }{ $count } segmen dari solstone for { $literal2 } menunggu diunggah
    }

linux.terminal.control.waitinganswer = { $ws1 }menunggu: { $answer }

linux.terminal.malformedcommand = format perintah salah

linux.terminal.reason.differentjournal = aplikasi lama menggunakan jurnal yang berbeda

linux.terminal.reason.forbidden = jurnal tidak mengizinkannya

linux.terminal.reason.httpstatus = jurnal mengembalikan kesalahan

linux.terminal.reason.journaltooold = versi jurnal terlalu usang

linux.terminal.reason.journalunreachable = jurnal tidak dapat dijangkau

linux.terminal.reason.nooldpairing = pemasangan lama tidak ditemukan

linux.terminal.reason.operationconflict = dua permintaan bentrok

linux.terminal.reason.other = akan mencoba lagi

linux.terminal.reason.paireddevicenotfound = pemasangan lama tidak ditemukan

linux.terminal.reason.protocolunsupported = jurnal perlu diperbarui

linux.terminal.reason.replayforbidden = permintaan itu sudah pernah digunakan

linux.terminal.reason.requestinvalid = permintaan tidak diterima

linux.terminal.reason.selfreplacement = aplikasi lama memiliki pemasangan yang sama

linux.terminal.reason.targetconflict = pemasangan lama sudah diganti

linux.terminal.reason.twooldpairings = lebih dari satu pemasangan lama ditemukan

linux.terminal.state.stoppedbyerrorrestartingerror = berhenti karena kesalahan, memulai ulang: { $error }

linux.terminal.state.stoppedbyitself = mesin berhenti sendiri

linux.terminal.takeover.couldnotremoveerror = tidak dapat menghapus { $value1 }: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 } bukan layanan solstone for { $literal1 }, jadi tidak ada yang diubah.

linux.terminal.takeover.stillrunning = solstone for { $literal1 } masih berjalan.

linux.terminal.takeover.stillstopping = solstone for { $literal1 } masih dalam proses berhenti.

linux.terminal.takeover.wouldnotstop = solstone for { $literal1 } tidak berhenti.

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = tidak dapat menyimpan pengaturan terminal: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = tidak dapat mengaktifkan terminal: { $error }

linux.terminal.warning = peringatan: { $detail }

linux.tile.manage = kelola di petak

linux.tile.moreoptions = opsi lainnya

linux.tile.notice.busy = terlalu banyak petak yang terbuka di jurnal Anda. tutup salah satu yang tidak Anda gunakan, atau coba lagi nanti.

linux.tile.notice.cantopenhere = petak tidak dapat dibuka di komputer ini.

linux.tile.notice.closed = petak ini ditutup. buka lagi dari beranda jika masih ada.

linux.tile.notice.offline = jurnal Anda tidak dapat dijangkau saat ini. hubungkan kembali untuk membuka petak ini.

linux.tile.reload = muat ulang

linux.tile.reloadtile = muat ulang petak

linux.tile.unpin = keluarkan dari beranda

linux.ui.terminalterminalstatus = terminal: { $terminal-status }

linux.welcome.alert = hubungkan jurnal Anda untuk mendapatkan peringatan dari jurnal.

linux.welcome.another = gunakan komputer lain

linux.welcome.back = ‹ kembali

linux.welcome.begin = mari mulai mengingat

linux.welcome.confirm = saat Anda mengonfirmasi, kenangan Anda yang menunggu akan masuk ke jurnal ini.

linux.welcome.connect = hubungkan jurnal Anda

linux.welcome.connectsubmit = hubungkan

linux.welcome.create = buat jurnal Anda

linux.welcome.demodevices = perangkat

linux.welcome.demonetwork = jaringan

linux.welcome.demopair = pasangkan perangkat

linux.welcome.existing = saya sudah punya jurnal

linux.welcome.find = buka dasbor jurnal Anda di komputer tempat jurnal berjalan atau di perangkat lain yang sudah dipasangkan dengannya. di ponsel, mulai dari "lainnya". di tampilan jaringan, gulir ke perangkat dan pilih pasangkan perangkat.

linux.welcome.here = di perangkat ini

linux.welcome.intro = Anda dapat mulai sekarang. kenangan Anda menunggu di perangkat ini sampai Anda menghubungkan jurnal Anda.

linux.welcome.legendbook = di jurnal Anda

linux.welcome.legenddevice = di perangkat ini

linux.welcome.legendplay = putar ulang animasi

linux.welcome.linux = linux

linux.welcome.local = kenangan Anda menunggu di perangkat ini sampai Anda menghubungkan jurnal Anda.

linux.welcome.mac = mac

linux.welcome.range = hubungkan jurnal Anda terlebih dahulu agar Anda hanya perlu memilih seberapa jauh ke belakang satu kali.

linux.welcome.save = perangkat ini tidak dapat menyimpan pilihan Anda. coba lagi.

linux.welcome.service = mulai aplikasi solstone dari beranda untuk menggunakan tautan pemasangan.

linux.welcome.some = sebagian kenangan menunggu di perangkat ini.

linux.welcome.startingdetail = memulai aplikasi solstone agar Anda dapat menempel tautan pemasangan.

linux.welcome.title = selamat datang di solstone.

linux.welcome.unknown = perangkat ini belum dapat menampilkan jumlah lengkapnya.

linux.welcome.waiting = { $count ->
   *[other] { $formatted } kenangan menunggu
}

linux.welcome.where = tunjukkan di mana

linux.welcome.windows = windows

linux.window.addmore = tambahkan lagi

linux.window.allcaughtup = semua sudah terkini

linux.window.audioactivityonly = di bagian layar, nonaktifkan "aktivitas saja", simpan pengaturan, lalu mulai ulang aplikasi.

linux.window.audiobreath = aplikasi solstone menerima suara untuk jurnal Anda, meskipun layar nonaktif.

linux.window.audioinputs = mikrofon dan suara komputer

linux.window.audiounavailable = periksa pengaturan suara Anda, lalu nonaktifkan audio dan aktifkan kembali.

linux.window.available = tersedia

linux.window.brightharbor = bright · harbor

linux.window.browserdiscard = buang halaman browser yang menunggu

linux.window.browserdiscardcommit = buang halaman

linux.window.browserdiscardconfirm = halaman browser yang masih menunggu masuk ke jurnal Anda akan dihapus dari komputer ini.

linux.window.browserdiscarded = dibuang

linux.window.browserdiscardfailed = tidak dapat menyelesaikan pembuangan. yang tersisa masih ada di komputer ini.

linux.window.browserroomfull = ruang untuk halaman browser di komputer ini penuh. tidak ada halaman baru yang masuk sampai halaman yang sedang menunggu sudah masuk ke jurnal Anda atau Anda membuangnya.

linux.window.browsers = browser

linux.window.browsersbreath = di situs yang Anda izinkan, ekstensi solstone menerima teks dan tata letak kasar halaman, dan semuanya masuk ke jurnal Anda.

linux.window.browsersgap = halaman masuk dari ekstensi solstone. tidak ada sakelar untuk itu di sini.

linux.window.cancel = batal

linux.window.checkingyourjournal = memeriksa jurnal Anda.

linux.window.choosefiles = pilih file…

linux.window.choosenewdownloadname = pilih nama baru agar file yang sudah ada tetap tersimpan

linux.window.close = tutup

linux.window.connectajournal = hubungkan jurnal

linux.window.connected = terhubung

linux.window.connection = koneksi

linux.window.everythinginyourjournal = semuanya ada di jurnal Anda

linux.window.exitfullscreen = keluar dari layar penuh

linux.window.files = file

linux.window.foregroundtitleurlidle = { $route }; latar depan { $foreground }; judul { $title }; URL { $url }; tanpa aktivitas { $idle }

linux.window.goesalongwithit = yang menyertainya

linux.window.help = bantuan

linux.window.home = ‹ beranda

linux.window.home.vcb176487 = beranda

linux.window.import = impor

linux.window.keptonthiscomputer = disimpan di komputer ini

linux.window.kilobytes = { $size } KB

linux.window.lastreached = terakhir dijangkau

linux.window.lasttakenin = terakhir diterima

linux.window.leftout = dikecualikan

linux.window.megabytes = { $size } MB

linux.window.nothingyet = belum ada

linux.window.notpaired = belum dipasangkan

linux.window.obsidian = { $literal1 }

linux.window.offsub = Anda dapat mengaktifkannya kapan saja.

linux.window.ok = ok

linux.window.onthisdevice = di perangkat ini

linux.window.pause = jeda ▾

linux.window.recent = terbaru

linux.window.remove = keluarkan

linux.window.remove.vf022f0fa = keluarkan { $value1 }?

linux.window.resume = lanjutkan

linux.window.screen = layar

linux.window.screenactivityfailed = tidak dapat menyimpan aktivitas desktop di komputer ini. periksa ruang kosong, lalu pilih coba lagi.

linux.window.screenaudioandactivitystillon = audio dan aktivitas masih aktif.

linux.window.screenaudiostillon = audio masih aktif.

linux.window.screenbreath = aplikasi solstone menerima apa yang ada di layar Anda untuk jurnal Anda. aktivitas desktop dimulai bersama layar kecuali Anda menonaktifkannya di bawah.

linux.window.screenloginunavailable = tidak dapat memeriksa sesi mana yang berada di depan.

linux.window.screenloginunavailabledetail = tidak dapat memeriksa sesi mana yang berada di depan. periksa apakah { $literal1 } berjalan, lalu pilih coba lagi.

linux.window.screenmissingelements = penerimaan layar tidak dapat dimulai: { $literal1 } tidak memiliki { $elements }. instal plugin { $literal1 } { $literal2 }, good, dan base dengan pengelola paket Anda, lalu pilih coba lagi.

linux.window.screenmissingelementsx11 = penerimaan layar tidak dapat dimulai: { $literal1 } tidak memiliki { $elements }. instal plugin { $literal1 } good dan base dengan pengelola paket Anda, lalu pilih coba lagi.

linux.window.screenretrying = penerimaan layar tidak dimulai pada percobaan pertama. mencoba lagi sebentar lagi.

linux.window.screensharingnotallowed = berbagi layar tidak diizinkan. pilih coba lagi untuk membagikan layar Anda, atau nonaktifkan layar untuk menghentikan aktivitas desktop.

linux.window.screensound = suara mencakup mikrofon Anda dan apa yang diputar komputer ini. jika salah satu tidak tersedia, yang lainnya tetap masuk.

linux.window.screenstartfailed = penerimaan layar tidak dapat dimulai.

linux.window.screenunreachable = tidak dapat terhubung ke desktop Anda.

linux.window.screenunreachabledetail = tidak dapat terhubung ke sesi desktop Anda. pilih coba lagi, atau keluar dari sesi lalu masuk lagi.

linux.window.screenwaiting = menunggu menerima layar.

linux.window.sidebar = bilah samping

linux.window.sofar = sejauh ini

linux.window.somethingyouwereaddingdidntfinish = sesuatu yang sedang Anda tambahkan tidak selesai disimpan. tambahkan lagi.

linux.window.sources = sumber

linux.window.startatlogin = buka saat masuk

linux.window.startsatlogin = aplikasi solstone dimulai saat Anda masuk ke sesi di komputer ini.

linux.window.status = status

linux.window.status.vaff1290e = ‹ status

linux.window.takeoutphotos.action.addmissingparts = tambahkan bagian yang hilang…

linux.window.takeoutphotos.action.addmoreparts = tambahkan bagian lagi…

linux.window.takeoutphotos.action.cancel = batal

linux.window.takeoutphotos.action.cancelimport = batalkan impor

linux.window.takeoutphotos.action.cancelscan = batalkan pemindaian

linux.window.takeoutphotos.action.chooseanotherfolder = pilih folder lain…

linux.window.takeoutphotos.action.choosearchives = pilih bagian arsip…

linux.window.takeoutphotos.action.chooseexporttoresume = pilih ekspor untuk dilanjutkan…

linux.window.takeoutphotos.action.choosefolder = pilih folder yang sudah diekstrak…

linux.window.takeoutphotos.action.close = tutup

linux.window.takeoutphotos.action.dismiss = tutup

linux.window.takeoutphotos.action.done = selesai

linux.window.takeoutphotos.action.locateexport = cari ekspor…

linux.window.takeoutphotos.action.openreview = tinjau di jurnal Anda

linux.window.takeoutphotos.action.openupdates = buka pembaruan

linux.window.takeoutphotos.action.remove = keluarkan

linux.window.takeoutphotos.action.removea11y = keluarkan { $name } dari pilihan

linux.window.takeoutphotos.action.rescantoresume = pindai ulang untuk melanjutkan

linux.window.takeoutphotos.action.scanagain = pindai lagi

linux.window.takeoutphotos.action.scanexport = pindai ekspor

linux.window.takeoutphotos.action.startfreshscan = mulai pemindaian baru

linux.window.takeoutphotos.action.stophere = berhenti di sini

linux.window.takeoutphotos.action.tryagain = coba lagi

linux.window.takeoutphotos.action.viewinjournal = lihat di jurnal Anda

linux.window.takeoutphotos.availability.featuredisabled = pemindaian foto Google Takeout belum siap di build ini. ekspor Anda tetap di tempatnya dan tidak disalin.

linux.window.takeoutphotos.availability.markunconfirmed = konfirmasi tanda jurnal Anda sebelum memindai ekspor Google Takeout. tidak ada yang masuk ke jurnal Anda sampai Anda melakukannya.

linux.window.takeoutphotos.availability.offline = jurnal Anda tidak dapat dijangkau saat ini. aplikasi solstone memerlukan jurnal Anda untuk memilih foto berkesan mana yang akan dimasukkan. coba lagi setelah terhubung.

linux.window.takeoutphotos.availability.serviceunavailable = pemindaian foto Google Takeout tidak tersedia saat ini. ekspor Anda tetap di tempatnya dan tidak disalin.

linux.window.takeoutphotos.availability.unpaired = hubungkan jurnal untuk mengimpor foto Google Takeout. jurnal Anda memilih foto berkesan mana yang akan dimasukkan.

linux.window.takeoutphotos.cancelconfirm.heading = berhenti memasukkan foto?

linux.window.takeoutphotos.cancelconfirm.keepgoing = lanjutkan

linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
   *[other] { $display } foto sudah cocok dengan foto di jurnal Anda dan tetap terkait.
}

linux.window.takeoutphotos.cancelconfirm.received = { $count ->
   *[other] { $display } foto sudah sampai di jurnal Anda dan tetap di sana; Anda dapat meninjau impor ini atau menghapus foto satu per satu di jurnal Anda.
}

linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
   *[other] { $display } foto tersisa tidak akan dimasukkan.
}

linux.window.takeoutphotos.cancelconfirm.stop = berhenti memasukkan foto

linux.window.takeoutphotos.cancelconfirm.untouched = ekspor Anda tetap tidak tersentuh.

linux.window.takeoutphotos.cancelled.bodynone = tidak ada yang ditambahkan ke jurnal Anda. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.cancelled.heading = impor dibatalkan

linux.window.takeoutphotos.cancelled.nomore = tidak ada lagi foto yang akan masuk. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.cancelled.received = { $count ->
   *[other] { $display } foto yang sudah sampai tetap di jurnal Anda.
}

linux.window.takeoutphotos.cancelled.stoppedheading = impor dihentikan

linux.window.takeoutphotos.completed.availability = { $count ->
   *[other] foto yang disimpan jurnal Anda muncul pada hari masing-masing setelah jurnal Anda mendeskripsikannya.
}

linux.window.takeoutphotos.completed.localdups = { $count ->
    *[other] { $display } salinan duplikat di dalam ekspor ini digabung secara lokal.
}

linux.window.takeoutphotos.completed.maincopyplain = ekspor Anda tetap di tempatnya sebagai salinan utama Anda.

linux.window.takeoutphotos.completed.maincopyreceived = ekspor Anda tetap di tempatnya sebagai salinan utama Anda. Anda dapat meninjau impor ini atau menghapus foto satu per satu di jurnal Anda.

linux.window.takeoutphotos.completed.matched.allbody = { $count ->
   *[other] semua { $display } foto yang dipilih cocok dengan foto yang sudah ada di jurnal Anda dan dikaitkan tanpa menambahkan salinan lain.
}

linux.window.takeoutphotos.completed.matched.heading = foto Google Takeout cocok

linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
   *[other] { $display } foto yang dipilih cocok dengan foto yang sudah ada di jurnal Anda dan dikaitkan tanpa menambahkan salinan lain.
}

linux.window.takeoutphotos.completed.otherleftout = { $count ->
    *[other] { $display } foto lain yang dipilih sebelumnya tidak disertakan di jurnal Anda dan tetap tidak disertakan.
}

linux.window.takeoutphotos.completed.othermatched = { $count ->
    *[other] { $display } foto lain yang dipilih cocok dengan foto yang sudah ada di jurnal Anda dan dikaitkan tanpa menambahkan salinan lain.
}

linux.window.takeoutphotos.completed.othersuppressed = { $count ->
    *[other] { $display } foto lain yang dipilih sebelumnya dikeluarkan dari jurnal Anda dan tetap tidak disertakan.
}

linux.window.takeoutphotos.completed.received.heading = foto Google Takeout diterima

linux.window.takeoutphotos.completed.received.plain = { $count ->
   *[other] { $display } foto sampai di jurnal Anda.
}

linux.window.takeoutphotos.completed.received.single = { $count ->
   *[other] { $display } foto sampai di jurnal Anda ({ $date }).
}

linux.window.takeoutphotos.completed.received.span = { $display } foto sampai di jurnal Anda ({ $earliest } hingga { $latest }).

linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
   *[other] semua { $display } foto yang dipilih sebelumnya tidak disertakan di jurnal Anda dan tetap tidak disertakan.
}

linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    *[other] semua { $display } foto yang dipilih sebelumnya dikeluarkan dari jurnal Anda dan tetap tidak disertakan.
}

linux.window.takeoutphotos.completed.stayedout.heading = tidak ada foto baru yang ditambahkan

linux.window.takeoutphotos.destination = tujuan

linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
   *[other] { $display } sebelumnya tidak disertakan di jurnal Anda (tetap tidak disertakan)
}

linux.window.takeoutphotos.details.linked = { $count ->
    *[other] { $display } cocok dengan yang sudah ada di jurnal Anda (dikaitkan)
}

linux.window.takeoutphotos.details.localdups = { $count ->
    *[other] { $display } salinan duplikat digabung dalam ekspor
}

linux.window.takeoutphotos.details.otherleftout = { $count ->
   *[other] { $display } item lain tidak disertakan
}

linux.window.takeoutphotos.details.summary = detail impor

linux.window.takeoutphotos.details.suppressed = { $count ->
    *[other] { $display } sebelumnya dikeluarkan dari jurnal Anda (tetap tidak disertakan)
}

linux.window.takeoutphotos.details.unreadable = { $count ->
   *[other] { $display } item yang tidak dapat dibaca dilewati
}

linux.window.takeoutphotos.details.unsupported = { $count ->
   *[other] { $display } foto dalam format yang tidak didukung dilewati
}

linux.window.takeoutphotos.discovery.a11y.scanphotos = tinjau dan pindai foto dari { $name }

linux.window.takeoutphotos.discovery.action.scanphotos = pindai foto…

linux.window.takeoutphotos.discovery.guarantee = dipindai di tempatnya. seluruh arsip tidak disalin, hanya foto berkesan yang masuk, dan ekspor Anda tetap menjadi salinan utama.

linux.window.takeoutphotos.discovery.kindphotos = kemungkinan ekspor Google Foto

linux.window.takeoutphotos.discovery.kindphotosmixedexport = kemungkinan ekspor Google Foto · ekspor campuran

linux.window.takeoutphotos.discovery.kindphotosmixedzip = kemungkinan ekspor Google Foto · ZIP campuran

linux.window.takeoutphotos.discovery.mixedcaveat = produk Google Takeout lain dalam ekspor ini tidak diimpor di sini. untuk memasukkan produk Google Takeout lain yang didukung, minta ekspor terpisah tanpa Google Foto.

linux.window.takeoutphotos.discovery.reasonphotos = daftar ZIP cocok dengan Google Foto.

linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
   *[other] daftar ZIP cocok dengan Google Foto di { $display } bagian.
}

linux.window.takeoutphotos.empty.noeligible.body = aplikasi solstone tidak menemukan foto JPEG atau PNG yang memenuhi syarat untuk diperiksa di ekspor ini. ekspor Anda tetap tidak tersentuh.

linux.window.takeoutphotos.empty.noeligible.heading = tidak ada foto yang memenuhi syarat untuk diperiksa

linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
   *[other] tidak ada foto berkesan yang ditemukan dari { $display } foto yang diperiksa. ekspor Anda tetap tidak tersentuh.
}

linux.window.takeoutphotos.empty.nomemorable.heading = tidak ada foto berkesan untuk dimasukkan

linux.window.takeoutphotos.empty.nophotos.body = aplikasi solstone tidak menemukan file foto untuk diperiksa di ekspor ini. ekspor Anda tetap tidak tersentuh.

linux.window.takeoutphotos.empty.nophotos.heading = tidak ada foto ditemukan untuk diperiksa

linux.window.takeoutphotos.failed.archive.body = satu atau beberapa bagian arsip tampak rusak atau tidak lengkap. unduh ulang bagian yang terdampak atau minta ekspor baru dari Google Takeout, lalu coba lagi. tidak ada yang disalin.

linux.window.takeoutphotos.failed.archive.bodypartial = satu atau beberapa bagian arsip tampak rusak atau tidak lengkap. unduh ulang bagian yang terdampak atau minta ekspor baru dari Google Takeout, lalu pindai ulang untuk memasukkan foto yang tersisa. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.failed.archive.heading = tidak dapat membaca arsip ini

linux.window.takeoutphotos.failed.encrypted.body = aplikasi solstone tidak dapat memindai arsip yang dilindungi kata sandi. ekstrak terlebih dulu lalu pilih foldernya. tidak ada yang disalin.

linux.window.takeoutphotos.failed.encrypted.heading = tidak dapat membaca arsip terenkripsi

linux.window.takeoutphotos.failed.folder.body = aplikasi solstone tidak dapat menyelesaikan pembacaan folder ini. pastikan folder berisi file lokal yang dapat dibaca tanpa pintasan, alias, atau placeholder khusus cloud, lalu coba lagi. tidak ada yang disalin.

linux.window.takeoutphotos.failed.folder.bodypartial = aplikasi solstone tidak dapat menyelesaikan pembacaan folder ini. pastikan folder berisi file lokal yang dapat dibaca tanpa pintasan, alias, atau placeholder khusus cloud, lalu pindai ulang untuk memasukkan foto yang tersisa. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.failed.folder.heading = tidak dapat membaca folder ekspor ini

linux.window.takeoutphotos.failed.generic.body = terjadi kesalahan sebelum impor selesai. ekspor Anda tetap di tempatnya dan tidak disalin.

linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } ekspor Anda tetap di tempatnya dan tidak disalin.

linux.window.takeoutphotos.failed.generic.bodypartial = terjadi kesalahan sebelum impor selesai. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.failed.generic.heading = tidak dapat menyelesaikan impor foto Google Takeout

linux.window.takeoutphotos.failed.limit.body = ekspor ini memiliki lebih banyak file atau data daripada yang dapat ditangani satu impor di tempatnya. minta ekspor lengkap dari Google Takeout yang cakupannya lebih sempit, jangan menghilangkan bagian bernomor. tidak ada yang disalin.

linux.window.takeoutphotos.failed.limit.bodypartial = ekspor ini melampaui batas untuk satu impor di tempatnya. minta ekspor lengkap dari Google Takeout yang cakupannya lebih sempit, jangan menghilangkan bagian bernomor. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.failed.limit.heading = ekspor terlalu besar untuk diimpor sekaligus

linux.window.takeoutphotos.failed.limittgz.body = ekspor TGZ ini melampaui batas untuk impor TGZ. ekstrak terlebih dahulu dan pilih foldernya, atau minta ekspor ZIP atau ekspor lengkap dari Google Takeout yang cakupannya lebih sempit. tidak ada yang disalin.

linux.window.takeoutphotos.failed.limittgz.bodypartial = ekspor TGZ ini melampaui batas untuk impor TGZ. ekstrak terlebih dahulu dan pilih foldernya, atau minta ekspor ZIP atau ekspor lengkap dari Google Takeout yang cakupannya lebih sempit untuk memasukkan foto yang tersisa. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.failed.limittgz.heading = ekspor terlalu besar untuk impor TGZ

linux.window.takeoutphotos.failed.space.body = kosongkan ruang di tempat jurnal Anda berada, lalu mulai lagi. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.failed.space.bodypartial = kosongkan ruang di tempat jurnal Anda berada, lalu pindai ulang ekspor yang tidak berubah untuk memasukkan sisanya. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.failed.space.heading = ruang tidak cukup untuk jurnal Anda

linux.window.takeoutphotos.heading = foto Google Takeout

linux.window.takeoutphotos.how.b1 = dari bagian ZIP atau TGZ Anda atau folder ekspor yang sudah diekstrak, aplikasi solstone membaca secara lokal tanggal foto, lokasi, favorit, serta apakah item merupakan tangkapan layar, dibagikan, atau berada di tong sampah.

linux.window.takeoutphotos.how.b2 = jurnal Anda memilih foto berkesan mana yang termasuk dalam hari-hari Anda hanya dari detail tersebut; jalur file, nama file, nama album, dan daftar orang tetap berada di komputer ini.

linux.window.takeoutphotos.how.b3 = tidak ada gambar foto yang masuk ke jurnal Anda sampai Anda mengonfirmasi, dan setelah itu hanya salinan kecil dari foto yang dipilih yang masuk.

linux.window.takeoutphotos.how.b4 = foto yang dibagikan tidak disertakan kecuali Anda menandainya sebagai favorit.

linux.window.takeoutphotos.how.b5 = versi ini membaca foto JPEG dan PNG; video dilewati, dan format foto lain seperti HEIC dilewati serta dihitung.

linux.window.takeoutphotos.how.b6 = arsip TGZ memerlukan pembacaan lokal kedua untuk foto yang dipilih setelah Anda mengonfirmasi.

linux.window.takeoutphotos.how.b7 = placeholder khusus cloud tidak diunduh, dan ini tidak pernah masuk ke Google atau terus memeriksa ekspor Anda dengan sendirinya.

linux.window.takeoutphotos.how.trigger = cara kerja pemindaian

linux.window.takeoutphotos.interrupted.changedheading = dijeda · ekspor berubah

linux.window.takeoutphotos.interrupted.changedscanbody = karena ekspor berubah selama pemindaian, mulai pemindaian baru. tidak ada yang masuk ke jurnal Anda.

linux.window.takeoutphotos.interrupted.changedtransferbody = karena ekspor berubah sejak pemindaian, mulai pemindaian baru untuk memasukkan foto yang tersisa.

linux.window.takeoutphotos.interrupted.errorbodyinplace = sesuatu memutus impor ini sebelum selesai. pindai ulang ekspor yang tidak berubah dan konfirmasi lagi untuk memasukkan foto yang tersisa.

linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } pindai ulang ekspor yang tidak berubah dan konfirmasi lagi untuk memasukkan foto yang tersisa.

linux.window.takeoutphotos.interrupted.errorbodyrechoose = sesuatu memutus impor ini sebelum selesai. pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan foto yang tersisa.

linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan foto yang tersisa.

linux.window.takeoutphotos.interrupted.missingbody = hubungkan kembali drive atau cari ekspor yang tidak berubah untuk memindai ulang dan menyelesaikan pemasukan sisanya.

linux.window.takeoutphotos.interrupted.missingheading = tidak dapat melanjutkan · ekspor tidak ditemukan

linux.window.takeoutphotos.interrupted.offlineautobody = dilanjutkan otomatis jika jurnal Anda terhubung kembali sebelum proses ini kedaluwarsa; jika tidak, Anda dapat memindai ulang ekspor yang tidak berubah untuk menyelesaikannya.

linux.window.takeoutphotos.interrupted.offlineautoheading = dijeda · menunggu jurnal Anda

linux.window.takeoutphotos.interrupted.offlinemanualheading = dijeda · jurnal tidak dapat dijangkau

linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = jurnal Anda tidak dapat dijangkau. setelah terhubung kembali, pindai ulang ekspor yang tidak berubah dan konfirmasi lagi untuk memasukkan foto yang tersisa.

linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = jurnal Anda tidak dapat dijangkau. setelah terhubung kembali, pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan foto yang tersisa.

linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    *[other] { $display } foto tersisa untuk dimasukkan. pindai ulang ekspor yang tidak berubah dan konfirmasi lagi untuk memasukkan sisanya.
}

linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    *[other] { $display } foto tersisa untuk dimasukkan. pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan sisanya.
}

linux.window.takeoutphotos.interrupted.restartbodyunknown = impor Anda sebelumnya tidak selesai. pilih lagi ekspor yang tidak berubah untuk memindai ulang dan mengonfirmasi untuk memasukkan foto yang tersisa.

linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
   *[other] impor dijeda pada { $doneDisplay } dari { $totalDisplay } foto yang dipilih
}

linux.window.takeoutphotos.interrupted.restartheadingplain = impor dijeda

linux.window.takeoutphotos.interrupted.scanbody = tidak ada yang masuk ke jurnal Anda. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.interrupted.scanheading = pemindaian tidak selesai

linux.window.takeoutphotos.issue.cloud.body = aplikasi solstone tidak akan membuka placeholder khusus cloud agar tidak memicu unduhan. unduh seluruh ekspor secara lokal terlebih dahulu, lalu pilih lagi.

linux.window.takeoutphotos.issue.cloud.heading = { $count ->
   *[other] { $display } file belum diunduh ke komputer ini
}

linux.window.takeoutphotos.issue.gap.bodyplural = Google Takeout dapat menaruh foto di satu bagian dan file tanggalnya di bagian lain. tambahkan bagian { $missing } sebelum memindai agar foto cocok dengan file tanggalnya di seluruh bagian.

linux.window.takeoutphotos.issue.gap.bodysingular = Google Takeout dapat menaruh foto di satu bagian dan file tanggalnya di bagian lain. tambahkan bagian { $missing } sebelum memindai agar foto cocok dengan file tanggalnya di seluruh bagian.

linux.window.takeoutphotos.issue.gap.headingplural = bagian { $missing } tidak ada

linux.window.takeoutphotos.issue.gap.headingsingular = bagian { $missing } tidak ada

linux.window.takeoutphotos.issue.location.body = pilih file atau folder di drive lokal, bukan pintasan, alias, atau folder jaringan. tidak ada yang disalin.

linux.window.takeoutphotos.issue.location.heading = lokasi ekspor tidak didukung

linux.window.takeoutphotos.issue.mixed.body = dari satu ekspor Google Takeout, pilih bagian ZIP atau TGZ bernomor yang berbeda-beda.

linux.window.takeoutphotos.issue.mixed.heading = bagian ini tidak dapat dipindai bersama

linux.window.takeoutphotos.issue.notphotos.body = aplikasi solstone tidak menemukan ekspor Google Foto di pilihan Anda. file Anda tetap tidak tersentuh.

linux.window.takeoutphotos.issue.notphotos.bodysuggested = ini tampak seperti { $kind }, bukan Google Foto. pilih dengan "pilih file…" sebagai gantinya.

linux.window.takeoutphotos.issue.notphotos.heading = tidak ada Google Foto ditemukan di sini

linux.window.takeoutphotos.issue.pickerlimit.body = Anda dapat memilih hingga 128 bagian arsip sekaligus, jadi pilihan ini dibersihkan, termasuk bagian yang dipilih sebelumnya. pilih lagi semua bagian dalam batch hingga 128 dengan "tambahkan bagian lagi…" sebelum memulai satu pemindaian. batas ini tidak berarti Anda memerlukan ekspor baru, dan impor sebelumnya maupun impor yang dijeda tetap tidak tersentuh.

linux.window.takeoutphotos.issue.pickerlimit.heading = terlalu banyak bagian arsip dipilih sekaligus

linux.window.takeoutphotos.issue.unreadable.body = aplikasi solstone tidak dapat membuka ekspor lokal ini. periksa apakah file dapat dibaca di drive lokal lalu coba lagi. tidak ada yang disalin.

linux.window.takeoutphotos.issue.unreadable.heading = tidak dapat membaca pilihan Anda

linux.window.takeoutphotos.picker.helper = pilih semua bagian ZIP atau TGZ dari satu ekspor, atau pilih folder Google Takeout yang sudah diekstrak.

linux.window.takeoutphotos.preparing.archives = { $count ->
   *[other] { $display } bagian arsip dipilih ({ $size })
}

linux.window.takeoutphotos.preparing.folder = folder ekspor yang sudah diekstrak: { $folder }

linux.window.takeoutphotos.preparing.tgznote = bagian TGZ dibaca dari awal sampai akhir, jadi pemindaian dan pemasukan foto yang dipilih masing-masing membaca arsip satu kali secara lokal.

linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
   *[other] bagian { $parts } dipilih. Google Takeout tidak menyebutkan jumlah total bagian dalam satu ekspor, jadi tambahkan bagian yang tersisa sebelum memindai.
}

linux.window.takeoutphotos.prescan.disclosure = ekspor Anda tetap di tempatnya dan tetap menjadi salinan utama Anda. aplikasi solstone tidak pernah menyalin seluruh arsip, dan hanya foto berkesan yang masuk sebagai salinan kecil. ekspor besar dapat memerlukan waktu cukup lama untuk dibaca secara lokal.

linux.window.takeoutphotos.recap.leftout = { $count ->
   *[other] { $display } foto yang dipilih sebelumnya tidak disertakan di jurnal Anda dan tetap tidak disertakan.
}

linux.window.takeoutphotos.recap.matched = { $count ->
   *[other] { $display } foto yang dipilih cocok dengan foto yang sudah ada di jurnal Anda dan tetap terkait.
}

linux.window.takeoutphotos.recap.none = belum ada foto baru yang sampai.

linux.window.takeoutphotos.recap.received = { $count ->
   *[other] { $display } foto sudah sampai di jurnal Anda dan tetap di sana.
}

linux.window.takeoutphotos.recap.suppressed = { $count ->
    *[other] { $display } foto yang dipilih sebelumnya dikeluarkan dari jurnal Anda dan tetap tidak disertakan.
}

linux.window.takeoutphotos.review.body = pemindaian selesai. tinjau foto yang dipilih, rentang tanggal, dan detail di jurnal Anda sebelum ada yang masuk. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.review.bodyresuming = pemindaian ulang ekspor Anda yang tidak berubah selesai. konfirmasi di jurnal Anda untuk memasukkan foto yang tersisa. ekspor Anda tetap di tempatnya.

linux.window.takeoutphotos.review.heading = siap ditinjau di jurnal Anda

linux.window.takeoutphotos.review.headingresuming = siap dikonfirmasi di jurnal Anda

linux.window.takeoutphotos.scan.localdetail = membaca detail foto dan mencocokkan tanggal secara lokal. belum ada foto yang dimasukkan.

linux.window.takeoutphotos.scan.localheading = memindai ekspor Anda di tempatnya…

linux.window.takeoutphotos.scan.partcounter = bagian { $done } dari { $total }

linux.window.takeoutphotos.scan.photoschecked = { $count ->
   *[other] { $display } foto diperiksa
}

linux.window.takeoutphotos.scan.photosfound = { $count ->
   *[other] { $display } foto ditemukan
}

linux.window.takeoutphotos.scan.selectingdetail = jurnal Anda sedang memilih foto mana yang termasuk dalam hari-hari Anda dari detail tersebut. belum ada foto yang dimasukkan.

linux.window.takeoutphotos.scan.selectingheading = memilih foto berkesan bersama jurnal Anda…

linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
   *[other] { $display } item yang tidak dapat dibaca dilewati
}

linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
   *[other] { $display } foto dalam format yang tidak didukung dilewati
}

linux.window.takeoutphotos.tile.attention = foto Google Takeout · buka impor untuk melihat alasannya

linux.window.takeoutphotos.tile.paused = foto Google Takeout

linux.window.takeoutphotos.tile.review = tinjau foto Google Takeout

linux.window.takeoutphotos.tile.scanning = foto Google Takeout

linux.window.takeoutphotos.tile.scanningword = memindai

linux.window.takeoutphotos.tile.sending = { $count ->
   *[other] { $doneDisplay } dari { $totalDisplay } foto Google Takeout
}

linux.window.takeoutphotos.transfer.arrived = { $count ->
   *[other] { $display } foto sampai di jurnal Anda.
}

linux.window.takeoutphotos.transfer.availability = foto yang disimpan jurnal Anda muncul pada hari masing-masing setelah jurnal Anda mendeskripsikannya.

linux.window.takeoutphotos.transfer.heading = memasukkan foto yang dipilih…

linux.window.takeoutphotos.transfer.linked = { $count ->
   *[other] { $display } foto cocok dengan foto yang sudah ada di jurnal Anda dan dikaitkan tanpa menambahkan salinan lain.
}

linux.window.takeoutphotos.transfer.progressarrived = { $count ->
   *[other] { $doneDisplay } dari { $totalDisplay } foto sampai di jurnal Anda
}

linux.window.takeoutphotos.transfer.progressfinished = { $count ->
   *[other] { $doneDisplay } dari { $totalDisplay } foto yang dipilih selesai
}

linux.window.takeoutphotos.transfer.tgznote = membaca foto yang dipilih dari arsip TGZ Anda secara lokal.

linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
   *[other] { $display } item yang tidak dapat dibaca dilewati selama pemindaian.
}

linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
   *[other] { $display } foto dalam format yang tidak didukung dilewati selama pemindaian.
}

linux.window.takeoutphotos.unsupported.body = jurnal Anda perlu diperbarui untuk memilih foto dari pemindaian Google Takeout di tempat. ekspor Anda tetap di tempatnya dan tidak disalin.

linux.window.takeoutphotos.unsupported.heading = perbarui jurnal Anda untuk mengimpor foto Google Takeout

linux.window.technicaldetails = detail teknis

linux.window.terminal = terminal


linux.window.terminalrestarting = penerimaan terminal tidak dapat terus berjalan. pilih coba lagi.

linux.window.terminaltmuxmissing = tidak dapat menemukan { $literal1 } di komputer ini. instal { $literal1 }, lalu pilih coba lagi.

linux.window.terminalwaitinglegacy = solstone for { $literal1 } masih terinstal. jalankan { $literal2 } terminal on di terminal untuk memindahkannya.

linux.window.thecopyisalreadygonesothis = salinan sudah tidak ada, jadi ini hanya membersihkannya dari sini.

linux.window.thiscomputer = komputer ini

linux.window.thisremovesthecopyonthisdevice = ini menghapus salinan di perangkat ini. jurnal Anda mungkin masih memasukkan salinan yang sudah dimilikinya.

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = ini menghapus salinan di perangkat ini, jadi tidak akan sampai ke jurnal Anda.

linux.window.trying = mencoba…

linux.window.trynow = coba sekarang

linux.window.updates = pembaruan

linux.window.whatiswaiting = yang menunggu

linux.window.wontstartatlogin = aplikasi solstone tidak akan dimulai saat Anda masuk ke sesi di komputer ini. selama tidak berjalan, aplikasi tidak menerima apa pun, termasuk terminal.

linux.window.yourjournal = jurnal Anda

linux.window.yourjournal.vc43fd4d5 = jurnal · Anda

linux.technical.delete = hapus

linux.shell.lateafternoon = selamat sore

linux.doctor.label.windows = jendela aplikasi

linux.doctor.windows.ok = pemeriksaan untuk glow, petak, dan jendela jurnal lolos

linux.doctor.windows.other = doctor tidak dapat memastikan apakah glow, petak, dan jendela jurnal dapat dibuka. untuk bantuan, kunjungi { $url }

linux.doctor.windows.otherjournal = doctor tidak dapat memastikan apakah jendela jurnal dapat dibuka. untuk bantuan, kunjungi { $url }

linux.doctor.windows.othertiles = doctor tidak dapat memastikan apakah glow dan petak dapat dibuka. untuk bantuan, kunjungi { $url }

linux.glow.state.cantopenhere = glow belum dapat dibuka di komputer ini. lihat cara memperbaikinya

linux.pill.refusedwaitingcount = { $count ->
   *[other] pasangkan lagi · { $count } menunggu
}

linux.service.loginstartunchangeddetail = tidak dapat mengubah pengaturan buka saat masuk: { $error }. periksa dengan { $literal1 } atau kunjungi { $literal2 }.

linux.terminal.control.couldntusefoldererror = { $ws1 }tidak dapat menggunakan { $folder }: { $error } (detail di { $record }; bantuan: { $literal1 })

linux.terminal.reason.httpstatuscode = jurnal mengembalikan kesalahan { $code }

linux.terminal.reason.unknowncode = alasan tidak dikenal ({ $code })

linux.welcome.saveretrying = perangkat ini belum dapat menyimpan pilihan Anda. selama aplikasi solstone berjalan, pilihan Anda tetap berlaku dan aplikasi terus mencoba menyimpannya.

linux.window.keptpartial = { $size } (sebagian)

linux.windows.blocked = aplikasi tidak dapat memulai sandbox yang memisahkan konten web dari bagian lain aplikasi. di aplikasi solstone, buka "jurnal Anda" dan pilih "periksa status" untuk melihat opsi.

linux.windows.cantopen = jendela jurnal, glow, dan petak tidak dapat dibuka saat ini.

linux.windows.fix = untuk memperbaikinya, jalankan ini di terminal:

linux.windows.glowandtiles = glow dan petak tidak dapat dibuka saat ini.

linux.windows.journalonly = jurnal Anda tidak dapat dibuka di jendelanya sendiri saat ini.

linux.windows.missing = tidak ada di komputer ini: { $names }

linux.windows.notice = glow dan petak tidak dapat dibuka saat ini. buka "jurnal Anda" di aplikasi solstone atau jalankan { $command } di terminal untuk detailnya.

linux.windows.unknownpackage = untuk memperbaikinya, gunakan pengelola paket Anda untuk menginstal paket yang berisi komponen yang tidak ada.

linux.windows.approve = minta persetujuan

linux.windows.cancelled = penyiapan dibatalkan. Anda dapat mencoba lagi di sini nanti.

linux.windows.checking = memeriksa jendela…

linux.windows.damaged = aplikasi tidak dapat memverifikasi file penyiapannya. perbarui aplikasi solstone dan coba lagi. untuk bantuan, kunjungi support.solstone.app.

linux.windows.failed = aplikasi tidak dapat menyelesaikan penyiapan. pilih "periksa status" untuk mencoba lagi. untuk bantuan, kunjungi support.solstone.app.

linux.windows.incomplete = penyiapan tidak selesai untuk akun linux Anda. pilih "periksa status" untuk mencoba lagi.

linux.windows.inlineall = jendela jurnal, glow, dan petak tidak dapat dibuka saat ini.

linux.windows.inlinejournal = jurnal Anda tidak dapat dibuka di jendelanya sendiri saat ini.

linux.windows.missingtools = komputer ini tidak memiliki sesuatu yang diperlukan aplikasi untuk penyiapan. minta bantuan administrator. untuk detailnya, kunjungi support.solstone.app.

linux.windows.newer = komputer ini memiliki versi layanan jendela yang lebih baru. perbarui aplikasi solstone, lalu pilih "periksa status".

linux.windows.noadmin = linux tidak dapat memperoleh persetujuan. minta bantuan administrator, lalu coba lagi di sini.

linux.windows.offer = komputer ini memerlukan izin untuk memisahkan konten web dari bagian lain aplikasi. Anda tetap dapat menggunakan aplikasi dan membuka jurnal Anda di browser.

linux.windows.options = siapkan jendela

linux.windows.pending = menunggu linux menyelesaikan penyiapan…

linux.windows.permission = administrator dapat mengizinkan aplikasi memulai jendela ini dengan aman untuk akun linux Anda. linux akan meminta persetujuan untuk menjalankan dpkg. proses ini menginstal layanan sistem yang memeriksa file aplikasi bertanda tangan saat jendela memerlukannya.

linux.windows.ready = jendela lolos pemeriksaan. pilih "buka jurnal Anda" atau coba glow atau petak Anda lagi.

linux.windows.remove = administrator dapat menghapus solstone-window-service. tindakan ini menutup jendela yang menggunakannya untuk semua orang di komputer ini.

linux.windows.servicefailed = layanan yang memulai jendela ini tidak lolos pemeriksaan. pilih "periksa status" untuk mencoba lagi. untuk bantuan, kunjungi support.solstone.app.

linux.windows.unavailable = aplikasi tidak dapat menyiapkan jendela ini di komputer ini saat ini. Anda tetap dapat menggunakan jurnal Anda di browser. untuk bantuan, kunjungi support.solstone.app.

linux.windows.updates = aplikasi Anda tetap berada di folder home Anda. pembaruan biasa tidak akan meminta persetujuan lagi.

linux.windows.waiting = memeriksa apa yang diperlukan jendela ini…

linux.folders.software.confirmaction = masukkan paket tersebut

linux.folders.software.confirmbody = apa pun di dalamnya yang cocok dengan jenis dan rentang pilihan Anda akan masuk ke jurnal Anda. jumlahnya dapat mencapai ribuan file, dan file tersebut tetap ada di sana jika Anda menonaktifkan opsi ini nanti.

linux.folders.software.confirmtitle = masukkan paket perangkat lunak?

linux.folders.software.heading = paket perangkat lunak

linux.folders.software.leftout = paket perangkat lunak yang tidak disertakan

linux.folders.software.offnote = toolkit, pustaka kode, dan hasil build biasanya bukan hasil kerja Anda sendiri, jadi semuanya tidak disertakan kecuali Anda mengaktifkan opsi ini.

linux.folders.software.onnote = toolkit, pustaka kode, dan hasil build juga masuk, tetapi hanya yang cocok dengan jenis dan rentang pilihan Anda.

linux.folders.software.showall = tampilkan semua ({ $count })

linux.folders.software.staysnote = yang sudah ada di jurnal Anda tetap ada.

linux.folders.software.toggle = masukkan paket perangkat lunak

linux.home.screenlockunseen = aplikasi tidak dapat mengetahui kapan layar Anda terkunci, jadi mengunci layar tidak akan menghentikan penerimaan dari layar, dari aktivitas desktop, atau dari browser.

linux.local.home = beri tempat bagi kenangan Anda

linux.local.homeconnected = jurnal Anda sudah terhubung

linux.local.homefilling = kenangan Anda sedang masuk ke jurnal

linux.local.homeinvite = aktifkan sumber kapan saja. apa yang masuk akan menunggu di perangkat ini sampai Anda menghubungkan jurnal Anda.

linux.local.homeleft = { $count ->
       *[other] { $formatted } lagi yang belum masuk ke jurnal
    }

linux.local.homewaiting = { $count ->
       *[other] { $formatted } kenangan menunggu jurnal Anda
    }

linux.local.homewaitingline = setelah jurnal Anda terhubung, apa yang menunggu akan masuk ke jurnal.

linux.window.takeoutphotos.setupabove = hubungkan jurnal Anda di bagian "temukan ekspor" di atas untuk memindai foto Google Takeout.

linux.window.terminalbreath = aplikasi solstone menerima hanya sesi { $literal1 } Anda di komputer ini, termasuk yang Anda gunakan melalui { $literal2 }. semua yang diterima aplikasi dari sesi tersebut masuk ke jurnal Anda.

linux.window.nothingwaitingtosync = tidak ada yang menunggu sinkronisasi
