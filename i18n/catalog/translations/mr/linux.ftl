linux.about.ageday = { $count ->
    [one] { $formatted } दिवसापूर्वी
   *[other] { $formatted } दिवसांपूर्वी
}

linux.about.agehour = { $count ->
    [one] { $formatted } तासापूर्वी
   *[other] { $formatted } तासांपूर्वी
}

linux.about.ageminute = { $count ->
    [one] { $formatted } मिनिटापूर्वी
   *[other] { $formatted } मिनिटांपूर्वी
}

linux.about.app = Linux डेस्कटॉप ॲप

linux.about.block = { $app }{ $break }{ $journal }

linux.about.journal = जर्नल

linux.about.lastseen = { $journal } · शेवटचे दिसले { $age }

linux.about.now = आत्ताच

linux.about.unknown = जर्नलची आवृत्ती अज्ञात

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

linux.addmore.browseall = तुमच्या जर्नलमधील सर्व इंपोर्टर पहा

linux.addmore.browsealldesc = डायरी ॲप्स, ब्लॉग, AI चॅट, नोट्स आणि शरीर

linux.addmore.checkingstatusnote = स्थिती तपासत आहे…

linux.addmore.choosefiles = या कॉम्प्युटरवरील फाइल निवडा

linux.addmore.choosefilesdesc = PDF, ऑडिओ, इमेज किंवा ॲप एक्सपोर्ट

linux.addmore.devicesunavailable = तुमची इतर कोणती डिव्हाइस हे स्रोत वापरतात ते आत्ता लोड करता आले नाही.

linux.addmore.empty = "{ $query }" शी काहीही जुळले नाही.

linux.addmore.guide = मार्गदर्शक

linux.addmore.includesfamily = { $member } समाविष्ट आहे

linux.addmore.loadingnote = तुमचे जर्नल तपासत आहे…

linux.addmore.localbrowsersdesc = तुमच्या ब्राउझरमध्ये तुम्ही अनुमती दिलेल्या साइटवरील पेज

linux.addmore.localclaudecodedesc = तुम्ही Claude Code मध्ये जे टाइप केले ते, त्याआधीचे उत्तर आणि प्रत्येक सेशनचे शेवटचे उत्तर

linux.addmore.localcodexdesc = तुम्ही Codex मध्ये जे टाइप केले ते, त्याआधीचे उत्तर आणि प्रत्येक सेशनचे शेवटचे उत्तर

linux.addmore.localfoldersdesc = निवडलेल्या फोल्डरमधील नोट्स, दस्तऐवज आणि फोटो

linux.addmore.localobsidiandesc = लोकल vault मधील Markdown नोट्स

linux.addmore.localscreendesc = तुमची स्क्रीन आणि डेस्कटॉपवरील ॲक्टिव्हिटी

linux.addmore.localscreenshotsdesc = या कॉम्प्युटरवर सेव्ह केलेले स्क्रीनशॉट

linux.addmore.localterminaldesc = या कॉम्प्युटरवरील tmux सेशन

linux.addmore.needsjournal = जर्नल आवश्यक आहे

linux.addmore.offlinenote = आत्ता तुमच्या जर्नलशी संपर्क होत नाही. या कॉम्प्युटरवरील स्रोत आणि फाइल इंपोर्ट अजूनही काम करतात.

linux.addmore.openfailed = आत्ता तुमचे जर्नल उघडता आले नाही. पुन्हा प्रयत्न करा.

linux.addmore.openimports = तुमच्या जर्नलमधील इंपोर्ट उघडा

linux.addmore.opensources = तुमच्या जर्नलमधील स्रोत उघडा

linux.addmore.refusednote = तुमच्या जर्नलने हा कॉम्प्युटर स्वीकारणे बंद केले आहे. जर्नलशी कनेक्ट होणारे स्रोत, ॲप इंपोर्टर आणि तुमच्या इतर डिव्हाइससाठीचे स्रोत पाहण्यासाठी पुन्हा पेअर करा.

linux.addmore.searcharia = स्रोत, ॲप्स आणि इंपोर्ट शोधा

linux.addmore.searchplaceholder = स्रोत, ॲप्स किंवा एक्सपोर्ट शोधा

linux.addmore.sectionimports = फाइल किंवा दुसऱ्या ॲपमधून इंपोर्ट करा

linux.addmore.sectionlocal = या कॉम्प्युटरवर

linux.addmore.sectionlocalactive = आधीच सुरू आहे

linux.addmore.sectionotherdevices = तुमच्या इतर डिव्हाइसवर उपलब्ध

linux.addmore.sectionsyncs = तुमच्या जर्नलशी कनेक्शन

linux.addmore.servicedownnote = solstone ॲप आत्ता सुरू नाही किंवा प्रतिसाद देत नाही.

linux.addmore.setup = सेट अप करा

linux.addmore.unpairednote = जर्नलशी कनेक्ट होणारे स्रोत, ॲप इंपोर्टर आणि तुमच्या इतर डिव्हाइससाठीचे स्रोत पाहण्यासाठी जर्नल कनेक्ट करा.

linux.addmore.unsupportednote = येथे जर्नलचे स्रोत आणि इंपोर्टर पाहण्यासाठी तुमचे जर्नल अपडेट करा.

linux.addmore.usedon = { $devices } वर वापरले जाते

linux.agents.automationwarning = हे फक्त तुम्ही स्वतः टाइप करता त्या सेशनसाठी वापरा. येथे दुसरे टूल { $agent } चालवत असेल किंवा त्याच्याभोवती रॅपर म्हणून काम करत असेल तर हे टाळा, कारण ऑटोमॅटिक इनपुट तुमच्या इनपुटसारखेच दिसते.

linux.agents.checking = सेशन तपासत आहे…

linux.agents.checkingdetail = तुमची { $agent } सेशन तपासत आहे…

linux.agents.choicehelper = "चालू ठेवा" निवडल्यास तुमचा आधीचा इतिहास जर्नलमध्ये जातो आणि नवीन सेशनसाठी हा स्रोत चालू राहतो. "एकदा इंपोर्ट करा" निवडल्यास तुमचा आधीचा इतिहास एकदा जर्नलमध्ये येतो आणि हा स्रोत बंद राहतो.

linux.agents.claudecodebreath = तुम्ही Claude Code मध्ये जे टाइप केले ते आणि त्याआधीचे उत्तर, तसेच सेशन 30 मिनिटे शांत राहिल्यावर त्याचे शेवटचे उत्तर solstone ॲप घेते. हे सर्व तुमच्या जर्नलमध्ये जाते. टूल आउटपुट आणि इंटरॅक्टिव्ह नसलेली किंवा SDK सेशन यात येत नाहीत. Claude Code ने ठेवलेल्या ट्रान्सक्रिप्टपेक्षा जुने प्रॉम्प्ट उत्तराशिवाय येतात.

linux.agents.cli.about = Claude Code आणि Codex सेशन स्रोत व्यवस्थापित करा

linux.agents.cli.busyline = { $agent } सेशनवर काम सुरू आहे…

linux.agents.cli.helpwarning = हे फक्त तुम्ही स्वतः टाइप करता त्या सेशनसाठी वापरा. येथे दुसरे टूल Claude Code किंवा Codex चालवत किंवा रॅप करत असेल तर हे टाळा, कारण ऑटोमॅटिक इनपुट तुमच्यासारखेच दिसते.

linux.agents.cli.nonefound = Claude Code किंवा Codex चे सेशन लॉग त्यांच्या नेहमीच्या जागी आढळले नाहीत.

linux.agents.cli.notdetected = { $agent } चे सेशन लॉग नेहमीच्या जागी आढळले नाहीत.

linux.agents.cli.offabout = कोडिंग एजंट स्रोत बंद करा

linux.agents.cli.onabout = कोडिंग एजंट स्रोत चालू करा (आधीच्या इतिहासासह)

linux.agents.cli.onceabout = स्रोत चालू न करता आधीचा इतिहास एकदा इंपोर्ट करा

linux.agents.cli.oncestarted = तुमचा { $agent } इतिहास एकदा इंपोर्ट होत आहे. ते पूर्ण झाल्यावर { $agent } बंद राहील.

linux.agents.cli.statusabout = आढळलेले कोडिंग एजंट स्रोत आणि त्यांची स्थिती दाखवा

linux.agents.cli.statusline = { $agent }: { $state }

linux.agents.cli.turnedoff = { $agent } बंद आहे. तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

linux.agents.cli.turnedon = { $agent } चालू आहे, तुमच्या आधीच्या इतिहासासह.

linux.agents.cli.warning = सूचना: हे फक्त तुम्ही स्वतः टाइप करता त्या सेशनसाठी वापरा. येथे दुसरे टूल { $agent } चालवत किंवा रॅप करत असेल तर हे टाळा, कारण ऑटोमॅटिक इनपुट तुमच्यासारखेच दिसते.

linux.agents.codexbreath = तुम्ही Codex मध्ये जे टाइप केले ते आणि त्याआधीचे उत्तर, तसेच सेशन 30 मिनिटे शांत राहिल्यावर त्याचे शेवटचे उत्तर solstone ॲप घेते. हे सर्व तुमच्या जर्नलमध्ये जाते. टूल आउटपुट आणि इंटरॅक्टिव्ह नसलेली किंवा SDK सेशन यात येत नाहीत.

linux.agents.importing = इतिहास इंपोर्ट होत आहे…

linux.agents.importingdetail = तुमचा { $agent } इतिहास इंपोर्ट होत आहे…

linux.agents.importonce = एकदा इंपोर्ट करा

linux.agents.keepon = चालू ठेवा

linux.agents.paused = solstone ॲप पॉज केले असताना हे पॉज राहते.

linux.agents.staysinjournal = तुम्ही हे बंद केले तरी तुमच्या जर्नलमध्ये आधीच असलेले तसेच राहते.

linux.agents.trouble = तुमच्या { $agent } सेशनमध्ये समस्या आहे. तुमचे { $agent } सेशन लॉग वाचता येतात का, तुमच्या जर्नलशी संपर्क होतो का आणि ते अद्ययावत आहे का ते तपासा, मग पुन्हा प्रयत्न करा.

linux.agents.troublesub = पूर्ण करता आले नाही

linux.agents.turnoff = बंद करा

linux.agents.waiting = { $count ->
    [one] 1 सिंक होण्याच्या प्रतीक्षेत
   *[other] { $display } सिंक होण्याच्या प्रतीक्षेत
}

linux.bin.solstoneterminal.couldnotinstallsiginthandler = { $literal1 } हँडलर इंस्टॉल करता आला नाही: { $err }

linux.bin.solstoneterminal.couldnotinstallsigtermhandler = { $literal1 } हँडलर इंस्टॉल करता आला नाही: { $err }

linux.bin.solstoneterminal.executablemustbeabsolute = { $value1 }: एक्झिक्युटेबल फाइलचा पाथ पूर्ण असावा

linux.bin.solstoneterminal.nothinghere = { $value1 }: येथे काही नाही

linux.bin.solstoneterminal.stillrunning = { $value1 }: अजून सुरू आहे

linux.browser.status.browserconnected = ब्राउझर: { $value1 } कनेक्ट झाले

linux.browser.status.browserpagesthiscomputerwaiting = { $ws1 }या कॉम्प्युटरवरील ब्राउझर पेजचा { $value1 } डेटा तुमच्या जर्नलमध्ये जाण्याच्या प्रतीक्षेत आहे

linux.browser.status.chromeedge = Chrome किंवा Edge

linux.browser.status.ifyouhaventyet = { $ws1 }अजून केले नसेल, तर { $served } मध्ये solstone एक्सटेंशन जोडा: { $url }

linux.browser.status.n0kb = { $value1 } KB

linux.browser.status.n1mb = { $value1 } MB

linux.clipboard.agentinstructions = Linux साठी solstone ॲप (रिपॉझिटरी: { $repo })
    स्रोत: { $repository }
    सेटअप आणि रचनेसाठी { $install } वरील INSTALL.md वाचा.
    कॉन्फिगरेशन: { $config_path }
    भाग: { $captures_dir }
    लॉग: { $logs }
    सेवा: { $service }

linux.control.screenandaudioneedyourdesktopsession = स्क्रीन आणि ऑडिओ: यासाठी तुमच्या डेस्कटॉप सेशनची गरज आहे, पण ते सुरू नाही

linux.control.solstonefortmuxhadbeenstoppedso = { $ws1 }solstone for { $literal2 } थांबले होते, त्यामुळे टर्मिनल बंद राहते

linux.control.terminalhistorycontinued = { $ws1 }टर्मिनल इतिहास: पुढे सुरू आहे

linux.control.terminalhistorycontinuedundertheoldpairing = { $ws1 }टर्मिनल इतिहास: जुन्या पेअरिंगखाली पुढे सुरू आहे

linux.control.thesolstoneappdidnotanswerin = solstone ॲपने वेळेत प्रतिसाद दिला नाही. थोड्या वेळाने पुन्हा प्रयत्न करा.

linux.control.thesolstoneappisntrunning = { $ws1 }solstone ॲप सुरू नाही

linux.control.thesolstoneappisntrunningstart = solstone ॲप सुरू नाही. ते सुरू करून पुन्हा प्रयत्न करा.

linux.control.thesolstoneappisstartingtryagain = solstone ॲप सुरू होत आहे. थोड्या वेळाने पुन्हा प्रयत्न करा

linux.control.thisneedsattentionpleasecontactsupport = { $ws1 }याकडे लक्ष देण्याची गरज आहे: सपोर्टशी संपर्क साधा

linux.copy.aboutheading = solstone विषयी

linux.copy.aboutmadeby = { $literal1 } ने बनवलेले.

linux.copy.activityonly = फक्त ॲक्टिव्हिटी

linux.copy.activityroute = ॲक्टिव्हिटीचा मार्ग

linux.copy.anythingwaitingsyncstaysthis = सिंक होण्याच्या प्रतीक्षेत असलेले सर्व या कॉम्प्युटरवरच राहते. काय करायचे ते पाहण्यासाठी हे चालवा: { $literal1 }

linux.copy.anythingwaitingtosyncstaysonthiscomputerthe = सिंक होण्याच्या प्रतीक्षेत असलेले सर्व या कॉम्प्युटरवरच राहते. तुमच्या जर्नलशी संपर्क झाल्यावर solstone ॲप पुन्हा प्रयत्न करेल.

linux.copy.appsleftoutofdesktopactivity = डेस्कटॉपवरील ॲक्टिव्हिटीमधून वगळलेली ॲप्स

linux.copy.appversion = ॲपची आवृत्ती

linux.copy.attentioncount = { $count ->
    [one] { $formatted }: लक्ष देण्याची गरज आहे
   *[other] { $formatted }: लक्ष देण्याची गरज आहे
}

linux.copy.audio = ऑडिओ

linux.copy.audiointakecancontinue = ऑडिओ घेणे सुरू राहू शकते.

linux.copy.availablelogsareshownbelowcheckthenotesforg = उपलब्ध लॉग खाली दाखवले आहेत. कॉपी सेव्ह करण्याआधी खंड आहेत का ते तपासण्यासाठी नोंदी पहा.

linux.copy.cancelpairing = पेअरिंग रद्द करा

linux.copy.checkingstatus = स्थिती तपासत आहे…

linux.copy.checkstatus = स्थिती तपासा

linux.copy.choose = निवडा

linux.copy.choosefolder = फोल्डर निवडा

linux.copy.choosefolder.v4cba918b = फोल्डर निवडा…

linux.copy.chooseobsidianvault = तुमचा { $literal1 } vault निवडा

linux.copy.configfile = कॉन्फिगरेशन फाइल

linux.copy.confirming = पुष्टी करत आहे…

linux.copy.confirmyourjournalsmark = तुमच्या जर्नलच्या खुणेची पुष्टी करा

linux.copy.connected = याच्याशी कनेक्ट झाले

linux.copy.connecting = कनेक्ट होत आहे…

linux.copy.connectjournal = तुमच्या जर्नलशी कनेक्ट करा

linux.copy.copysaved = कॉपी सेव्ह केली.

linux.copy.couldntcheckwhetherallyoursettingsweresaved = तुमच्या सर्व सेटिंग्ज सेव्ह झाल्या का ते तपासता आले नाही. पुन्हा प्रयत्न करण्याआधी त्या पुन्हा वाचा.

linux.copy.couldntcheckwhetherintakepausedcheckstatusbe = डेटा घेणे पॉज झाले का ते तपासता आले नाही. पुन्हा प्रयत्न करण्याआधी स्थिती तपासा.

linux.copy.couldntcheckwhetherintakeresumedcheckstatusb = डेटा घेणे पुन्हा सुरू झाले का ते तपासता आले नाही. पुन्हा प्रयत्न करण्याआधी स्थिती तपासा.

linux.copy.couldntcheckwhetherpairingfinishedcheckstatus = पेअरिंग पूर्ण झाले का ते तपासता आले नाही. पुन्हा प्रयत्न करण्याआधी स्थिती तपासा.

linux.copy.couldntopenthatlinkvisitsupportsolstoneappo = ती लिंक उघडता आली नाही. { $literal1 } ला भेट द्या किंवा { $literal2 } वर ईमेल पाठवा.

linux.copy.couldntopenthesolstonewindow = solstone विंडो उघडता आली नाही

linux.copy.couldntopenthesolstonewindowopenxfordetails = solstone विंडो उघडता आली नाही. तपशिलासाठी { $path } उघडा.

linux.copy.couldntopenyourbrowsertryagainoropenyourjo = तुमचा ब्राउझर उघडता आला नाही. पुन्हा प्रयत्न करा किंवा नेहमीच्या पत्त्यावरून तुमचे जर्नल उघडा.

linux.copy.couldntpauseintaketryagain = डेटा घेणे पॉज करता आले नाही. पुन्हा प्रयत्न करा.

linux.copy.couldntreadthelogfilestryagain = लॉग फाइल वाचता आल्या नाहीत. पुन्हा प्रयत्न करा.

linux.copy.couldntreadthelogstryagain = लॉग वाचता आले नाहीत. पुन्हा प्रयत्न करा.

linux.copy.couldntreadthesolstoneappsstatuscheckwhethe = solstone ॲपची स्थिती वाचता आली नाही. ते सुरू आहे का ते तपासा आणि पुन्हा प्रयत्न करा.

linux.copy.couldntreadyoursettingstryagainbeforemaking = तुमच्या सेटिंग्ज वाचता आल्या नाहीत. बदल करण्याआधी पुन्हा प्रयत्न करा.

linux.copy.couldntrestartthesolstoneappcheckthedetails = solstone ॲप रीस्टार्ट करता आले नाही. तपशील तपासा आणि पुन्हा प्रयत्न करा.

linux.copy.couldntresumeintaketryagain = डेटा घेणे पुन्हा सुरू करता आले नाही. पुन्हा प्रयत्न करा.

linux.copy.couldntsaveactivityintaketryagain = ॲक्टिव्हिटी घेणे सेव्ह करता आले नाही. पुन्हा प्रयत्न करा.

linux.copy.couldntsaveallyoursettingsyoureditsarestill = तुमच्या सर्व सेटिंग्ज सेव्ह करता आल्या नाहीत. तुमचे बदल अजून येथेच आहेत. पुन्हा प्रयत्न करा.

linux.copy.couldntsavethecopytrysavingtoanotherfolder = कॉपी सेव्ह करता आली नाही. दुसऱ्या फोल्डरमध्ये सेव्ह करून पहा.

linux.copy.couldntsaveyouranswertryagain = तुमचे उत्तर सेव्ह करता आले नाही. पुन्हा प्रयत्न करा.

linux.copy.couldntsaveyoursettingscheckthedetailsthent = तुमच्या सेटिंग्ज सेव्ह करता आल्या नाहीत. तपशील तपासा आणि पुन्हा प्रयत्न करा.

linux.copy.couldntstartthesolstoneappcheckthedetailsth = solstone ॲप सुरू करता आले नाही. तपशील तपासा आणि पुन्हा प्रयत्न करा.

linux.copy.couldntverify = पडताळता आले नाही

linux.copy.couldntverifyjournalso = तुमच्या जर्नलची पडताळणी झाली नाही, त्यामुळे काहीही कनेक्ट झाले नाही. पुन्हा प्रयत्न करा किंवा पेअरिंग लिंक पेस्ट करा.

linux.copy.couldntworkoutthismarksotheresnothingtoco = ही खूण तयार करता आली नाही, त्यामुळे तुलना करण्यासाठी काही नाही. तुमचे सध्याचे पेअरिंग वापरात राहील.

linux.copy.couldntworkoutyourjournalsmarksotheresnot = त्या जर्नलची खूण तयार करता आली नाही, त्यामुळे तुलना करण्यासाठी काही नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा प्रयत्न करा.

linux.copy.countwaitingsync = { $count } सिंक होण्याच्या प्रतीक्षेत

linux.copy.d1 = हे चालू असताना, solstone ॲप तुम्ही या कॉम्प्युटरवर घेतलेले स्क्रीनशॉट घेते आणि तुमचे जर्नल प्रत्येक स्क्रीनशॉट तुम्ही तो ज्या मिनिटाला घेतला त्याच मिनिटाला ठेवते.

linux.copy.d10 = काही स्क्रीनशॉट टूल्स तुम्ही सांगितल्यावरच सेव्ह करतात आणि सेव्ह न झालेला स्क्रीनशॉट जर्नलमध्ये येत नाही.

linux.copy.d15 = याविषयी अधिक

linux.copy.d8 = या कॉम्प्युटरवर Screenshots फोल्डर आढळले नाही. तुमचे स्क्रीनशॉट ज्या फोल्डरमध्ये सेव्ह होतात ते निवडा.

linux.copy.d8pickertitle = तुमचे स्क्रीनशॉट ज्या फोल्डरमध्ये सेव्ह होतात ते निवडा

linux.copy.desktopactivity = डेस्कटॉपवरील ॲक्टिव्हिटी

linux.copy.desktopactivityisonwheneverthesolstoneapptak = जेव्हा solstone ॲप तुमची स्क्रीन घेते तेव्हा डेस्कटॉपवरील ॲक्टिव्हिटी चालू असते आणि पॉज केल्यावर दोन्ही पॉज होतात. तुम्ही ॲपसोबत जे ॲप, विंडोचे शीर्षक, वेब पत्ते आणि सक्रिय किंवा वापरात नसलेला वेळ शेअर करता, ते सर्व solstone ॲप घेते आणि तुमच्या जर्नलमध्ये जाते.

linux.copy.doesthismatchyourjournal = हे तुमच्या जर्नलशी जुळते का?

linux.copy.drawcursor = कर्सर दाखवा

linux.copy.enterawholenumbergreaterthan0 = 0 पेक्षा मोठा पूर्णांक टाका.

linux.copy.foundjournalthiscomputer = या कॉम्प्युटरवर तुमचे जर्नल आढळले

linux.copy.from = { $folder } मधून

linux.copy.getafreshlink = नवीन लिंक मिळवा

linux.copy.gethelp = मदत घ्या

linux.copy.healthdetails = सिस्टमच्या स्थितीचा तपशील

linux.copy.heldinvitechecking = तपासत आहे…

linux.copy.heldinvitediscard = आमंत्रण टाकून द्या

linux.copy.heldinviteneedsupdatebody = या आमंत्रणासाठी शेअरिंगला सपोर्ट करणारी तुमच्या जर्नलची नवीन आवृत्ती आवश्यक आहे. हे आमंत्रण या डिव्हाइसवर सेव्ह राहते, त्यामुळे ते पुन्हा पाठवून घ्यावे लागणार नाही. तुमचे जर्नल अपडेट झाल्यावर पुन्हा प्रयत्न करा.

linux.copy.heldinviteneedsupdatetitle = तुमचे जर्नल हे आमंत्रण अजून उघडू शकत नाही

linux.copy.heldinvitenotreadybody = तुमचे जर्नल अजून सेट अप किंवा रिस्टोअर होत आहे. हे आमंत्रण या डिव्हाइसवर सेव्ह राहते, त्यामुळे ते पुन्हा पाठवून घ्यावे लागणार नाही. तुमच्या जर्नलमध्ये पूर्ण करा, मग पुन्हा प्रयत्न करा.

linux.copy.heldinvitenotreadytitle = तुमचे जर्नल अजून तयार नाही

linux.copy.heldinvitestillneedsupdate = आत्ताच तपासले. तुमचे जर्नल अजूनही हे आमंत्रण उघडू शकत नाही.

linux.copy.heldinvitestillnotready = आत्ताच तपासले. तुमचे जर्नल अजूनही सेट अप किंवा रिस्टोअर होत आहे.

linux.copy.heldinviteunreachable = आत्ता तुमचे जर्नल तपासता आले नाही. आमंत्रण या डिव्हाइसवर अजूनही सेव्ह आहे. थोड्या वेळाने पुन्हा प्रयत्न करा.

linux.copy.help = मदत

linux.copy.helpreport = समस्या कळवा

linux.copy.intake = डेटा घेणे

linux.copy.intakeisntrunning = डेटा घेणे सुरू नाही.

linux.copy.intakeispauseduntilyouresume = तुम्ही पुन्हा सुरू करेपर्यंत डेटा घेणे पॉज केले आहे.

linux.copy.intakeisrunning = डेटा घेणे सुरू आहे.

linux.copy.journal = जर्नल

linux.copy.journal3 = तुमचे जर्नल

linux.copy.journaldetails = जर्नलचा तपशील

linux.copy.journallinkinvalidbody = तुमच्या चॅटमधून पूर्ण लिंक कॉपी करा आणि ती पुन्हा उघडा.

linux.copy.journallinkinvalidtitle = ही जर्नल लिंक वैध नाही.

linux.copy.journalneedsupdatebeforeit = या नोट्स घेण्यासाठी तुमच्या जर्नलला अपडेट आवश्यक आहे. त्या या कॉम्प्युटरवर प्रतीक्षेत आहेत.

linux.copy.journalsetupaction = या कॉम्प्युटरवर जर्नल सेट अप करा

linux.copy.journalsetupfailed = तुमचे जर्नल तयार करता आले नाही. कशाकडे लक्ष देण्याची गरज आहे ते पाहण्यासाठी टर्मिनलमध्ये { $literal1 } चालवा.

linux.copy.journalsetupinbrowser = तुमच्या ब्राउझरमध्ये सेटअप पूर्ण करा.

linux.copy.journalsetupinstall = जर्नल इंस्टॉल करा

linux.copy.journalsetupnotinstalled = जर्नल या कॉम्प्युटरवर अजून इंस्टॉल केलेले नाही.

linux.copy.journalsetupopenfailed = तुमचे जर्नल तयार झाले आहे, पण ब्राउझर उघडला नाही. सेटअप पूर्ण करण्यासाठी टर्मिनलमध्ये { $literal1 } चालवा.

linux.copy.journalsetuppreparing = तुमचे जर्नल तयार होत आहे…

linux.copy.keepdesktopactivityonwhilepaused = पॉज केले असताना डेस्कटॉपवरील ॲक्टिव्हिटी चालू ठेवा

linux.copy.lastchecked = शेवटचे तपासले

linux.copy.lastdelivery = शेवटची पोहोच

linux.copy.lastdeliveryvalue = शेवटची पोहोच: { $value }

linux.copy.linuxdoesnotclassifyprivatewindows = Linux खाजगी विंडो ओळखत नाही.

linux.copy.mark = खूण

linux.copy.markunavailable = खूण उपलब्ध नाही

linux.copy.markunavailablesecond = उपलब्ध नाही

linux.copy.moveit = ते हलवा

linux.copy.movesolstonetmux = solstone for { $literal1 } मध्ये हलवायचे का?

linux.copy.needahandreachahumanwerehappytohelp = मदत हवी आहे का? आमच्याशी संपर्क साधा. आम्हाला मदत करायला आनंद होईल.

linux.copy.needattention = लक्ष देण्याची गरज आहे

linux.copy.needsattention = लक्ष देण्याची गरज आहे

linux.copy.newpairingcancelled = नवीन पेअरिंग रद्द झाले

linux.copy.newpairingcancelledyourcurrentpairingstaysin = नवीन पेअरिंग रद्द झाले. तुमचे सध्याचे पेअरिंग वापरात राहील.

linux.copy.nologfilesareavailableyettryagainafterusing = अजून लॉग फाइल उपलब्ध नाहीत. ॲप वापरल्यानंतर पुन्हा प्रयत्न करा.

linux.copy.norecentlogsareavailableyettryagainafterusi = अलीकडचे लॉग अजून उपलब्ध नाहीत. ॲप वापरल्यानंतर पुन्हा प्रयत्न करा.

linux.copy.notpresented = न · दाखवलेली

linux.copy.notesprogress = { $count ->
    [one] { $found } पैकी { $sent } नोट तुमच्या जर्नलमध्ये
   *[other] { $found } पैकी { $sent } नोट्स तुमच्या जर्नलमध्ये
}

linux.copy.nothingthiscomputerhaskept = या कॉम्प्युटरने ठेवलेले काहीही या लिंकने त्या जर्नलमध्ये गेले नाही. तुम्ही चुकीची लिंक पेस्ट केली असेल किंवा काहीतरी बरोबर नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा प्रयत्न करा, किंवा { $literal1 } वर ईमेल पाठवा, आम्ही मदत करू.

linux.copy.nothingwaitinggoesintoyourjournaluntilyoudo = तुम्ही पुष्टी करेपर्यंत प्रतीक्षेत असलेले काहीही तुमच्या जर्नलमध्ये जात नाही.

linux.copy.noticealerts = या कॉम्प्युटरवरील नोटिफिकेशन

linux.copy.noticealertsoff = बंद. तुमच्या डेस्कटॉप सेशनमधून डेस्कटॉप बॅनर मिळवण्यासाठी हे चालू करा.

linux.copy.noticealertson = चालू. नवीन नोटिफिकेशन डेस्कटॉप बॅनर म्हणून दिसतात.

linux.copy.noticeapionly = तुमच्या जर्नलमध्ये नोटिफिकेशनचा इतिहास अजून तयार नाही. तो येथे उघडण्यासाठी तुमचे जर्नल अपडेट करा.

linux.copy.noticedenied = हा कॉम्प्युटर नोटिफिकेशनचा इतिहास उघडू शकत नाही.

linux.copy.noticeheadless = डेस्कटॉप नसलेल्या कमांड-लाइन इंस्टॉलेशनवर बॅनर दिसत नाहीत. त्याऐवजी तुमच्या जर्नलमध्ये नोटिफिकेशनचा इतिहास उघडा.

linux.copy.noticehistory = नोटिफिकेशनचा इतिहास

linux.copy.noticehistorybody = तुमच्या जर्नलमध्ये सेव्ह केलेली नोटिफिकेशन उघडा.

linux.copy.noticehistoryopen = नोटिफिकेशनचा इतिहास उघडा

linux.copy.noticelocked = तुमचे जर्नल अनलॉक करा, मग नोटिफिकेशनचा इतिहास पुन्हा उघडून पहा.

linux.copy.noticeportal = काही Linux डेस्कटॉपवर बॅनरवर क्लिक केल्यावर ॲप उघडत नाही. क्लिक केल्यावर काही झाले नाही तर येथे नोटिफिकेशनचा इतिहास उघडा.

linux.copy.noticesection = नोटिफिकेशन

linux.copy.noticeunavailable = या सेशनमध्ये कोणत्याही डेस्कटॉप नोटिफिकेशन सेवेने प्रतिसाद दिला नाही. नोटिफिकेशनचा इतिहास येथे अजूनही काम करतो.

linux.copy.noticeunsupported = तुमच्या जर्नलमध्ये अजून नोटिफिकेशनचा इतिहास नाही.

linux.copy.notpaired = पेअर केलेले नाही

linux.copy.notreachingyourjournalrightnow = आत्ता तुमच्या जर्नलशी संपर्क होत नाही

linux.copy.notthisdevice = या डिव्हाइसवर नाही

linux.copy.notyet = अजून नाही

linux.copy.obsidian = { $literal1 }

linux.copy.obsidianwarning = तुमच्या जर्नलमध्ये दुसऱ्या डिव्हाइसवरून आलेला { $vault } नावाचा vault आधीच आहे. पुढे सुरू ठेवल्यास दोन्ही डिव्हाइसवरील बदल तुमच्या जर्नलमध्ये जातील.

linux.copy.obsidianwarningdate = तुमच्या जर्नलमध्ये दुसऱ्या डिव्हाइसवरून आलेला { $vault } नावाचा vault आधीच आहे, शेवटचे अपडेट { $date }. पुढे सुरू ठेवल्यास दोन्ही डिव्हाइसवरील बदल तुमच्या जर्नलमध्ये जातील.

linux.copy.obsidianwarningdevice = तुमच्या जर्नलमध्ये { $device } वरून आलेला { $vault } नावाचा vault आधीच आहे. पुढे सुरू ठेवल्यास दोन्ही डिव्हाइसवरील बदल तुमच्या जर्नलमध्ये जातील.

linux.copy.obsidianwarningdevicedate = तुमच्या जर्नलमध्ये { $device } वरून आलेला { $vault } नावाचा vault आधीच आहे, शेवटचे अपडेट { $date }. पुढे सुरू ठेवल्यास दोन्ही डिव्हाइसवरील बदल तुमच्या जर्नलमध्ये जातील.

linux.copy.off = बंद

linux.copy.offmeansnonethreegoes = बंद म्हणजे तुमचा डेस्कटॉप काहीही करत असला तरी या तिन्हींपैकी काहीही तुमच्या जर्नलमध्ये जात नाही.

linux.copy.ofinyourjournal = { $total } पैकी { $done } तुमच्या जर्नलमध्ये

linux.copy.omittedbytes = { $count ->
    [one] { $break }[{ $formatted } बाइट वगळला]{ $break }
   *[other] { $break }[{ $formatted } बाइट वगळले]{ $break }
}

linux.copy.on = चालू

linux.copy.openthenetworkappinyourjournalandgetapairi = तुमच्या जर्नलमध्ये नेटवर्क व्ह्यू उघडा आणि पेअरिंग लिंक घ्या.

linux.copy.openyourjournal = तुमचे जर्नल उघडा

linux.copy.otherfilesinstaywheretheyare = { $folder } मधील इतर फाइल आहे तिथेच राहतात.

linux.copy.pairadevice = डिव्हाइस पेअर करा

linux.copy.pairagain = पुन्हा पेअर करा

linux.copy.pairing = पेअरिंग सुरू आहे…

linux.copy.pairingcancelledgetafreshpairinglinkfromyour = पेअरिंग रद्द झाले. तयार झाल्यावर तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या.

linux.copy.pairingdidntgothroughgetanewpairinglinkfro = पेअरिंग पूर्ण झाले नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा प्रयत्न करा.

linux.copy.pairinglink = पेअरिंग लिंक

linux.copy.partthisvaultcant = या vault चा काही भाग वाचता येत नाही. त्यातील फोल्डरच्या परवानग्या तपासा. उर्वरित vault तुमच्या जर्नलमध्ये जात राहतो.

linux.copy.pasteapairinglinkfromyourjournal = तुमच्या जर्नलमधील पेअरिंग लिंक पेस्ट करा.

linux.copy.pastepairinglink = पेअरिंग लिंक पेस्ट करा

linux.copy.pause = पॉज करा

linux.copy.paused = पॉज केले

linux.copy.pausing = पॉज करत आहे…

linux.copy.quit = solstone बंद करा

linux.copy.quitfailed = solstone ॲप थांबवता आले नाही. पुन्हा प्रयत्न करा.

linux.copy.readinglogs = लॉग वाचत आहे…

linux.copy.readrecentlogs = अलीकडचे लॉग वाचा

linux.copy.readsettingsagain = सेटिंग्ज पुन्हा वाचा

linux.copy.readthelogsbelowthenchoosewhethertosaveaco = खालील लॉग वाचा, मग कॉपी सेव्ह करायची का ते निवडा.

linux.copy.readthesolstoneappsrecentlogsbeforesavinga = सपोर्ट अहवालासाठी कॉपी सेव्ह करण्याआधी solstone ॲपचे अलीकडचे लॉग वाचा. येथून काहीही पाठवले जात नाही.

linux.copy.recentlogs = अलीकडचे लॉग

linux.copy.restarting = रीस्टार्ट होत आहे…

linux.copy.restartneeded = रीस्टार्ट आवश्यक आहे

linux.copy.restartthesolstoneapp = solstone ॲप रीस्टार्ट करा

linux.copy.resume = पुन्हा सुरू करा

linux.copy.resuming = पुन्हा सुरू होत आहे…

linux.copy.s1 = स्क्रीनशॉट

linux.copy.s10counting = तपासत आहे…

linux.copy.s10today = आजपासून सुरू करा

linux.copy.s11 = किती मागच्या दिवसांपासून सुरू करायचे ते निवडा, मग ते जर्नलमध्ये आणा.

linux.copy.s12 = तुमचे स्क्रीनशॉट मोजता आले नाहीत.

linux.copy.s14 = तुमच्या जर्नलमध्ये आधीच असलेला स्क्रीनशॉट तुम्ही फोल्डरमधून हटवला तरी तिथेच राहतो.

linux.copy.s15 = तुम्ही हे पॉज केले किंवा बंद केले तरी तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

linux.copy.s16computer = पॉज केले असताना तुम्ही घेतलेले स्क्रीनशॉट जर्नलमध्ये येत नाहीत.

linux.copy.s17 = तुमच्या जर्नलमध्ये आधीच असलेले स्क्रीनशॉट पुन्हा आणले जात नाहीत.

linux.copy.s19 = तुमच्या जर्नलमध्ये जाण्याच्या प्रतीक्षेत

linux.copy.s21 = जर्नल अपडेटची प्रतीक्षा आहे. तुमचे स्क्रीनशॉट या कॉम्प्युटरवर प्रतीक्षेत आहेत.

linux.copy.s22 = फोल्डर

linux.copy.s23 = solstone ॲप जे स्क्रीनशॉट म्हणून ओळखू शकते फक्त तेच जर्नलमध्ये येते.

linux.copy.s7 = आजच्या आधीचे

linux.copy.s9 = कोणतेही स्क्रीनशॉट येण्याआधी ते किती आहेत ते तुम्हाला दिसेल.

linux.copy.saveacopy = कॉपी सेव्ह करा…

linux.copy.savesettings = सेटिंग्ज सेव्ह करा

linux.copy.saving = सेव्ह होत आहे…

linux.copy.savingcopy = कॉपी सेव्ह होत आहे…

linux.copy.savingwritesexactlythepreviewabove = सेव्ह केल्यावर वरील प्रीव्ह्यूसारखेच जसेच्या तसे लिहिले जाते.

linux.copy.screen = स्क्रीन

linux.copy.screenandaudioarepauseduntilyouresumedesktop = तुम्ही पुन्हा सुरू करेपर्यंत स्क्रीन आणि ऑडिओ पॉज केले आहेत. डेस्कटॉपवरील ॲक्टिव्हिटी सुरू राहते.

linux.copy.screenandaudiostillpausedesktopactivitykeeps = तुम्ही हे चालू केल्यास, पॉज केल्यावर स्क्रीन आणि ऑडिओ थांबतात, पण डेस्कटॉपवरील ॲक्टिव्हिटी चालू राहते.

linux.copy.screenaudiodesktopactivity = स्क्रीन, ऑडिओ आणि डेस्कटॉपवरील ॲक्टिव्हिटी

linux.copy.screenintakeiswaiting = स्क्रीन घेणे प्रतीक्षेत आहे

linux.copy.screenshotslookback76 = मागील 30 दिवस

linux.copy.screenshotslookback77 = मागील 6 महिने

linux.copy.screenshotslookback78 = मागील वर्ष

linux.copy.screenshotslookback79 = सर्व काही

linux.copy.screenshotslookback80 = आजच्या आधीचे काहीही नाही

linux.copy.screenshotsprogress = { $count ->
    [one] { $total } पैकी { $done } स्क्रीनशॉट तुमच्या जर्नलमध्ये
   *[other] { $total } पैकी { $done } स्क्रीनशॉट तुमच्या जर्नलमध्ये
}

linux.copy.seconds = सेकंद

linux.copy.segmentinterval = भागाचे अंतर

linux.copy.settings = सेटिंग्ज

linux.copy.settingsactivityonlyhelp = फक्त डेस्कटॉपवरील ॲक्टिव्हिटी, स्क्रीन आणि आवाज बंद.

linux.copy.settingssaved = सेटिंग्ज सेव्ह झाल्या.

linux.copy.solstoneappcantread = solstone ॲप हा vault वाचू शकत नाही. त्याचे फोल्डर आहे आणि तो ज्या ड्राइव्हवर आहे तो कनेक्ट केलेला आहे याची खात्री करा. तोपर्यंत तुमच्या जर्नलमध्ये काहीही बदलत नाही.

linux.copy.solstoneappcouldntsave = solstone ॲपला या vault मध्ये ते कुठपर्यंत आले आहे हे सेव्ह करता आले नाही. या कॉम्प्युटरवर मोकळी जागा आहे का ते तपासा.

linux.copy.solstoneappdidntfind = solstone ॲपला या कॉम्प्युटरवर कोणताही vault आढळला नाही. त्याऐवजी त्याचे फोल्डर निवडा.

linux.copy.solstoneapptakesnotesone = solstone ॲप या कॉम्प्युटरवरील एका vault मधील नोट्स घेते. त्या सर्व तुमच्या जर्नलमध्ये जातात आणि त्यानंतर प्रत्येक नोट बदलताच जाते. तुमचा vault जसा आहे तसाच राहतो.

linux.copy.somenotescouldntgo = काही नोट्स तुमच्या जर्नलमध्ये जाऊ शकल्या नाहीत. solstone ॲप पुढच्या वेळी सुरू झाल्यावर त्या पुन्हा पाठवण्याचा प्रयत्न करते.

linux.copy.somethingansweredinsteadjournal = तुमच्या जर्नलऐवजी दुसऱ्या कशानेतरी उत्तर दिले

linux.copy.somethingansweredthiscomputerat = { $address } वर या कॉम्प्युटरला कशाने तरी प्रतिसाद दिला आणि ते या कॉम्प्युटरशी पेअर केलेले जर्नल नाही. तो पत्ता आता वापरणारे हे दुसरे डिव्हाइस असू शकते, किंवा ओळख रीसेट झाली असल्यास तुमचेच जर्नल असू शकते. "ज्याने उत्तर दिले" खालील खूण आता तुमच्या जर्नलवर दिसणाऱ्या खुणेशी जुळत असेल, तर हा कॉम्प्युटर पुन्हा पेअर करा.

linux.copy.somethingansweredthiscomputerthrough = रिलेमधून या कॉम्प्युटरला कशाने तरी प्रतिसाद दिला आणि ते या कॉम्प्युटरशी पेअर केलेले जर्नल नाही. हे थेट कनेक्शनइतके खात्रीशीर नाही.

linux.copy.starting = सुरू होत आहे…

linux.copy.startpaused = पॉज केलेल्या स्थितीत सुरू करा

linux.copy.startthesolstoneapp = solstone ॲप सुरू करा

linux.copy.statusunavailable = स्थिती उपलब्ध नाही

linux.copy.syncingjournal = तुमच्या जर्नलमध्ये सिंक होत आहे…

linux.copy.takestmuxsessionsallit = तुमचे { $literal1 } सेशन घेते आणि ते सर्व तुमच्या जर्नलमध्ये जाते. यासाठी या कॉम्प्युटरवर { $literal1 } आवश्यक आहे आणि हे { $literal2 } वर तसेच डेस्कटॉपशिवायही चालते.

linux.copy.terminal = टर्मिनल

linux.copy.thatdoesntmatch = जुळत नाही

linux.copy.thatfolderisntobsidian = ते फोल्डर { $literal1 } vault नाही, त्यामुळे solstone ॲपने ते जोडले नाही. vault चे स्वतःचे फोल्डर निवडा.

linux.copy.thatfoldersnamecan = त्या फोल्डरचे नाव तुमच्या जर्नलमधील vault चे नाव असू शकत नाही. फोल्डरचे नाव बदला आणि पुन्हा प्रयत्न करा.

linux.copy.thatpairinglinkisntonethesolstoneappcanrea = ती पेअरिंग लिंक solstone ॲप वाचू शकत नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा प्रयत्न करा.

linux.copy.thefolderisntonthiscomputer = { $folder } फोल्डर आता या कॉम्प्युटरवर नाही.

linux.copy.thelogpreviewwaslimitedmorelogtextmaybeava = { $ws1 }[लॉग प्रीव्ह्यू मर्यादित होता; आणखी लॉग मजकूर उपलब्ध असू शकतो]{ $ws1 }

linux.copy.thepairingchangedwhileyouwerecheckingitsmark = तुम्ही खूण तपासत असताना पेअरिंग बदलले. पुष्टी करण्याआधी सध्याची खूण तपासा.

linux.copy.thepairingwindowclosedgetanewpairinglinkfro = पेअरिंगची वेळ संपली. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या, मग पुन्हा प्रयत्न करा.

linux.copy.thesetakeeffectthenexttimethesolstoneappsta = "फक्त ॲक्टिव्हिटी" मधील बदल solstone ॲप पुढच्या वेळी सुरू झाल्यावर लागू होतील.

linux.copy.thesolstoneappcannowconnecttoyourjournal = solstone ॲप आता तुमच्या जर्नलशी कनेक्ट होऊ शकते.

linux.copy.thesolstoneapphasntansweredyetcheckforades = solstone ॲपने अजून प्रतिसाद दिला नाही. डेस्कटॉप शेअरिंगचा प्रश्न आला आहे का ते तपासा, मग स्थिती पहा.

linux.copy.thesolstoneapprestartedwithyoursavedsettings = solstone ॲप तुमच्या सेव्ह केलेल्या सेटिंग्जसह रीस्टार्ट झाले.

linux.copy.thewindowcouldntstartopenxfordetails = विंडो सुरू होऊ शकली नाही. तपशिलासाठी { $path } उघडा.

linux.copy.thewindowcouldntstarttryopeningitagain = विंडो सुरू होऊ शकली नाही. ती पुन्हा उघडून पहा.

linux.copy.thewindowneedsgtk46ornewercouldntloadits = या विंडोसाठी { $literal1 } 4.6 किंवा नवीन आवृत्ती आवश्यक आहे. तिच्या डेस्कटॉप लायब्ररी लोड करता आल्या नाहीत. तपशिलासाठी { $path } उघडा.

linux.copy.thisisjournal = हे तुमचे जर्नल आहे

linux.copy.thismovessolstonetmuxinto = हे solstone for { $literal1 } ला या ॲपमध्ये हलवते आणि ते कायमचे थांबते. त्याकडे प्रतीक्षेत असलेले सर्व या ॲपमधून तुमच्या जर्नलमध्ये जाते आणि जे जाऊ शकत नाही ते या कॉम्प्युटरवरच राहते. हे ॲप अजून पेअर केलेले नसल्यास, ते solstone for { $literal1 } वापरत असलेल्या जर्नलशी पेअर होते.

linux.copy.thisstartsthesolstoneappnow = हे solstone ॲप आत्ता सुरू करते. फक्त ही विंडो उघडल्याने डेटा घेणे सुरू होत नाही.

linux.copy.thisstartsthesolstoneappnowandatsigninopen = हे solstone ॲप आत्ता आणि लॉग इन केल्यावर सुरू करते. फक्त ही विंडो उघडल्याने डेटा घेणे सुरू होत नाही.

linux.copy.toolargebring = जर्नलमध्ये आणण्यासाठी खूप मोठे

linux.copy.tryagain = पुन्हा प्रयत्न करा

linux.copy.turningthisoffstopsbringing = हे बंद केल्याने बदल जर्नलमध्ये येणे थांबते. तुमच्या जर्नलमध्ये जे आधीच आहे ते तिथेच राहते आणि तुम्ही हे पुन्हा चालू करेपर्यंत प्रतीक्षेतील सर्व या कॉम्प्युटरवरच राहते.

linux.copy.turnoff = बंद करा

linux.copy.unavailable = उपलब्ध नाही

linux.copy.updateshow = ऑटोमॅटिक अपडेट चालू असल्यास, solstone इंस्टॉलरने या कॉम्प्युटरवर दोन्ही सेट अप केले असतील तेव्हा ॲप तुमच्या जर्नलसोबत अपडेट होते. नाहीतर --upgrade सह solstone इंस्टॉलर पुन्हा चालवा.

linux.copy.updatesjournalversion = जर्नलची आवृत्ती

linux.copy.usethisvault = हा vault वापरा

linux.copy.vault = vault

linux.copy.vaultsthiscomputer = या कॉम्प्युटरवरील vault

linux.copy.vaultwiththisnameis = या नावाचा vault तुमच्या जर्नलमध्ये आधीच आहे

linux.copy.versionvalue = ॲपची आवृत्ती: { $value }

linux.copy.viewdetails = तपशील पहा

linux.copy.waitingforthesolstoneapptoanswerifyourdeskt = solstone ॲपच्या प्रतिसादाची प्रतीक्षा आहे. तुमचा डेस्कटॉप काय शेअर करायचे ते विचारत असल्यास, तेथे निवडा.

linux.copy.waitingforyoutoconfirmyourjournalsmark = तुम्ही तुमच्या जर्नलच्या खुणेची पुष्टी करण्याची प्रतीक्षा आहे

linux.copy.waitingjournalupdate = जर्नल अपडेटच्या प्रतीक्षेत

linux.copy.waitingreachjournal = तुमच्या जर्नलपर्यंत पोहोचण्याच्या प्रतीक्षेत

linux.copy.waitingtosync = सिंक होण्याच्या प्रतीक्षेत

linux.copy.waitingvalue = सिंक होण्याच्या प्रतीक्षेत: { $value }

linux.copy.webaddressesturnsondesktopaccessibility = वेब पत्ते (डेस्कटॉप ॲक्सेसिबिलिटी चालू होते)

linux.copy.whatanswered = कशाने उत्तर दिले

linux.copy.windowtitles = विंडोची शीर्षके

linux.copy.windowtitlesleftoutofdesktopactivity = डेस्कटॉपवरील ॲक्टिव्हिटीमधून वगळलेली विंडोची शीर्षके

linux.copy.yesthisismyjournal = होय, हे माझे जर्नल आहे

linux.copy.your = तुमचे

linux.copy.yourcurrentpairingstaysinuseuntilyouconfirm = तुम्ही या खुणेची पुष्टी करेपर्यंत तुमचे सध्याचे पेअरिंग वापरात राहील.

linux.copy.yourjournalnotsetupyet = तुमचे जर्नल, अजून सेट अप केलेले नाही

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap = तुमच्या जर्नलच्या खुणेची पुष्टी झाली आहे, पण solstone ॲप रीस्टार्ट होऊ शकले नाही. पुन्हा प्रयत्न करा.

linux.copy.yourjournalsmarkisconfirmedbutthesolstoneap2 = तुमच्या जर्नलच्या खुणेची पुष्टी झाली आहे, पण solstone ॲपकडे लक्ष देण्याची गरज आहे. तपशील तपासा आणि पुन्हा प्रयत्न करा.

linux.copy.yourjournalsmarkunavailablerightnow = तुमच्या जर्नलची खूण, आत्ता उपलब्ध नाही

linux.copy.yoursettingsaresavedbutthesolstoneappcouldn = तुमच्या सेटिंग्ज सेव्ह झाल्या आहेत, पण solstone ॲप रीस्टार्ट होऊ शकले नाही. पुन्हा प्रयत्न करा.

linux.copy.yoursettingsaresavedrestartthesolstoneappto = तुमच्या सेटिंग्ज सेव्ह झाल्या आहेत. त्या आत्ता वापरण्यासाठी solstone ॲप रीस्टार्ट करा.

linux.copy.yoursettingschangedoutsidethiswindowreadthem = या विंडोच्या बाहेर तुमच्या सेटिंग्ज बदलल्या आहेत. सेव्ह करण्याआधी त्या पुन्हा वाचा.

linux.copy.yousaidthismarkdoesntmatchtheoneyourjourna2 = तुमच्या जर्नलवर दिसणाऱ्या खुणेशी ही खूण जुळत नाही असे तुम्ही सांगितले आहे. तुमचे सध्याचे पेअरिंग वापरात राहील. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या किंवा { $literal1 } वर ईमेल पाठवा, आम्ही मदत करू.

linux.desktop.anothercopyisalreadyrunning = solstone ॲपची दुसरी कॉपी आधीच सुरू आहे (तिच्याकडे { $busname } आहे), त्यामुळे ही कॉपी सुरू झाली नाही. तिची स्थिती तपासण्यासाठी हे चालवा: { $statuscommand }

linux.desktop.clipboardcommandexitedunsuccessfully = क्लिपबोर्ड कमांड अयशस्वी झाली

linux.desktop.couldnotopenyourjournalwaitforthesolstoneap = तुमचे जर्नल उघडता आले नाही. solstone ॲप पुन्हा कनेक्ट होण्याची वाट पहा, मग पुन्हा प्रयत्न करा.

linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand = कॉपी करता आले नाही. तुमच्या आवृत्त्या निवडून कॉपी करण्यासाठी `{ $literal1 } about` चालवा.

linux.desktop.couldntcopywithoutxinstallitorrunsolstonel = { $value1 } शिवाय कॉपी करता आले नाही. ते इंस्टॉल करा, किंवा तुमच्या आवृत्त्या निवडून कॉपी करण्यासाठी `{ $literal1 } about` चालवा.

linux.desktop.observercommandmustberoutedbytherunloopowne = observer कमांड रन-लूपच्या मालकाकडून राउट झाली पाहिजे

linux.doctor.cantreachyourdesktopxlogoutandbackintore = तुमच्या डेस्कटॉपशी संपर्क होत नाही ({ $value1 }); पुन्हा सुरू करण्यासाठी लॉग आउट करून लॉग इन करा

linux.doctor.couldnotreachthesessionbustocheckthepaneli = पॅनल आयकन तपासण्यासाठी सेशन बसशी संपर्क होऊ शकला नाही

linux.doctor.couldnotreadloginsessionsx = लॉग इन सेशन वाचता आले नाहीत: { $error }

linux.doctor.couldnotstarttheprobex = चाचणी सुरू करता आली नाही: { $error }

linux.doctor.displaynotsetstartsolstonelinuxfromthex11gr = { $literal1 } सेट नाही; { $literal3 } ग्राफिकल सेशनमधून { $literal2 } सुरू करा

linux.doctor.failedcount = { $count ->
    [one] { $count } अयशस्वी
   *[other] { $count } अयशस्वी
}

linux.doctor.followingsessionxwayland = सेशन { $session } वापरत आहे (Wayland)

linux.doctor.followingsessionxx11onx = सेशन { $session } वापरत आहे ({ $display } वर X11)

linux.doctor.gnomeneedsanextensionrunsolstonelinuxpanelic = { $literal1 } ला एक्सटेंशनची गरज आहे; { $literal2 } चालवा

linux.doctor.gstreamerelements = { $count ->
    [one] { $literal1 } एलिमेंट { $elements } नाही; { $literal2 } आणि good/base प्लगइन पॅकेजेस इंस्टॉल करा
   *[other] { $literal1 } एलिमेंट { $elements } नाहीत; { $literal2 } आणि good/base प्लगइन पॅकेजेस इंस्टॉल करा
}

linux.doctor.gstreamerinitializationfailedxinstallgstreamer = { $literal1 } सुरू करता आले नाही: { $error }; { $literal1 } 1.x इंस्टॉल करा

linux.doctor.label.desktopsession = डेस्कटॉप सेशन

linux.doctor.label.fail = अयशस्वी

linux.doctor.label.gstreamer = gstreamer

linux.doctor.label.na = लागू नाही

linux.doctor.label.ok = ठीक

linux.doctor.label.panelicon = पॅनल आयकन

linux.doctor.label.portal = xdg-desktop-portal

linux.doctor.label.pulse = pipewire (pulse)

linux.doctor.label.sessiontype = सेशन प्रकार

linux.doctor.label.synchealth = सिंक स्थिती

linux.doctor.label.systemduser = systemd --user

linux.doctor.label.warn = चेतावणी

linux.doctor.label.windows = ॲप विंडो

linux.doctor.label.x11capture = X11 स्क्रीन घेणे

linux.doctor.nodesktopsessionofyoursonthis = तुमच्या कॉम्प्युटरवर तुमचे कोणतेही डेस्कटॉप सेशन नाही; स्क्रीन आणि ऑडिओसाठी ते आवश्यक आहे

linux.doctor.nodesktopsessionofyoursonthiscomputernothing = तुमच्या कॉम्प्युटरवर तुमचे कोणतेही डेस्कटॉप सेशन नाही; तुम्ही येथे लॉग इन करेपर्यंत स्क्रीन आणि ऑडिओ प्रतीक्षेत राहतील (रिमोट लॉग इन केलेले सेशन मोजले जात नाही)

linux.doctor.notapplicablenognomeshellonthesessionbus = लागू नाही (सेशन बसवर { $literal1 } Shell नाही)

linux.doctor.notapplicablenox11display = लागू नाही ({ $literal1 } डिस्प्ले नाही)

linux.doctor.notapplicablewaylandsession = लागू नाही (Wayland सेशन)

linux.doctor.notregisterednotneededonx11usingximagesrc = नोंदणी झालेली नाही; { $literal1 } वर गरज नाही ({ $literal2 } वापरत आहे)

linux.doctor.okbrowserregistrationchromechromiumedgeandfir = ठीक{ $ws1 }ब्राउझरची नावनोंदणी{ $ws2 }chrome, chromium, edge आणि firefox

linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp = ठीक{ $ws1 }firefox (snap){ $ws2 }solstone ॲप सुरू करण्याची अनुमती आहे

linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso = ठीक{ $ws1 }firefox (snap){ $ws2 }solstone ॲप सुरू करण्याची अनुमती एकदा विचारते

linux.doctor.orgfreedesktopportaldesktopnotregisteredon = { $literal1 } सेशन बसवर नोंदणीकृत नाही; { $literal2 } इंस्टॉल किंवा सुरू करा

linux.doctor.orgfreedesktopportaldesktopregisteredonsession = { $literal1 } सेशन बसवर नोंदणीकृत आहे

linux.doctor.pipewiresrcvp8encandwebmmuxavailable = pipewiresrc, vp8enc आणि webmmux उपलब्ध

linux.doctor.probepanickedinspectservicelogsandretry = चाचणी panic झाली; सर्व्हिस लॉग तपासून पहा आणि पुन्हा प्रयत्न करा

linux.doctor.pulseaudiocompatibleserverreachable = { $literal1 }-सुसंगत सर्व्हरशी संपर्क होतो

linux.doctor.pulseaudiocompatibleserverunreachablexstartpip = { $literal1 }-सुसंगत सर्व्हरशी संपर्क होत नाही: { $error }; { $literal2 } Pulse किंवा { $literal1 } सुरू करा

linux.doctor.screenaudioanddesktopactivityareoff = स्क्रीन, ऑडिओ आणि डेस्कटॉपवरील ॲक्टिव्हिटी बंद आहेत

linux.doctor.sessionbusprobefailedxstartagraphicalsession = सेशन बसची कनेक्शन चाचणी अयशस्वी: { $error }; ग्राफिकल सेशन सुरू करा आणि { $literal1 } इंस्टॉल आहे याची खात्री करा

linux.doctor.sessionbusunreachablexstartagraphicalsession = सेशन बसशी संपर्क होत नाही: { $error }; ग्राफिकल सेशन सुरू करा आणि { $literal1 } इंस्टॉल आहे याची खात्री करा

linux.doctor.summary = { $ws1 }doctor: 10 तपासण्या, { $failed }, { $warnings }

linux.doctor.systemctlusernotreachableruninsideasystemdus = { $literal1 } शी संपर्क होत नाही; खात्याच्या systemd सेशनमध्ये चालवा

linux.doctor.systemctlusernotreachablexruninsideasystemd = { $literal1 } शी संपर्क होत नाही: { $error }; खात्याच्या systemd सेशनमध्ये चालवा

linux.doctor.thegnomeextensionisinstalledbutoffrunsolston = { $literal1 } एक्सटेंशन इंस्टॉल आहे पण बंद आहे; { $literal2 } चालवा

linux.doctor.thegnomeextensionisonbutnopaneliconyetlog = { $literal1 } एक्सटेंशन चालू आहे, पण अजून पॅनल आयकन नाही; तसेच राहिल्यास लॉग आउट करून पुन्हा लॉग इन करा

linux.doctor.thepaneliconextensionisinstalledlogoutandba = पॅनल आयकन एक्सटेंशन इंस्टॉल आहे; पूर्ण करण्यासाठी लॉग आउट करून पुन्हा लॉग इन करा

linux.doctor.thisdesktopcanshowthepanelicon = हा डेस्कटॉप पॅनल आयकन दाखवू शकतो

linux.doctor.timedoutafter2schecktheuserdbussessionand = 2 सेकंदांनी वेळ संपली; खात्याचे D-Bus सेशन आणि { $literal1 } तपासा

linux.doctor.unrecognizedsessiontypexwaylandorx11required = अपरिचित सेशन प्रकार '{ $value }'; { $literal1 } किंवा { $literal2 } आवश्यक आहे

linux.doctor.warnbrowserregistrationmissingoroutofdatefor = चेतावणी{ $ws1 }ब्राउझरची नावनोंदणी{ $ws2 }{ $value1 } साठी गहाळ किंवा जुनी झाली आहे; ती पुन्हा लिहिण्यासाठी solstone ॲप सुरू करा

linux.doctor.warnchromiumsnapcantreachthesolstoneappasn = चेतावणी{ $ws1 }chromium (snap){ $ws2 }solstone ॲपशी संपर्क करू शकत नाही; chromium च्या snap आवृत्तीला ते सुरू करण्याचा मार्ग नाही. chrome, edge किंवा firefox वापरा

linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe = चेतावणी{ $ws1 }firefox (snap){ $ws2 }solstone ॲप सुरू करण्याची अनुमती एकदा विचारते; तुम्ही दिलेले उत्तर doctor वाचू शकले नाही

linux.doctor.warnfirefoxsnaprefusedaskagain = चेतावणी{ $ws1 }firefox (snap){ $ws2 }firefox ला solstone ॲप सुरू करू न देण्याचे तुम्ही तुमच्या डेस्कटॉपला सांगितले आहे, त्यामुळे त्यातून काहीही घेतले जात नाही. पुन्हा विचारले जावे यासाठी हे चालवा:{ $ws3 }{ $command }

linux.doctor.warningcount = { $count ->
    [one] { $count } चेतावणी
   *[other] { $count } चेतावण्या
}

linux.doctor.warnxcantreachthesolstoneappfrominsideafl = चेतावणी{ $ws1 }{ $id }{ $ws1 }flatpak मधून solstone ॲपशी संपर्क करू शकत नाही; flatpak बाहेर इंस्टॉल केलेले chrome, edge किंवा firefox वापरा

linux.doctor.wayland = wayland

linux.doctor.windows.ok = ग्लो, टाइल आणि जर्नल विंडोच्या तपासण्या यशस्वी झाल्या

linux.doctor.windows.other = ग्लो, टाइल आणि जर्नल विंडो उघडू शकतात का हे doctor ला समजले नाही. मदतीसाठी { $url } ला भेट द्या

linux.doctor.windows.otherjournal = जर्नल विंडो उघडू शकते का हे doctor ला समजले नाही. मदतीसाठी { $url } ला भेट द्या

linux.doctor.windows.othertiles = ग्लो आणि टाइल उघडू शकतात का हे doctor ला समजले नाही. मदतीसाठी { $url } ला भेट द्या

linux.doctor.x11randrandximagesrcavailable = { $literal1 } RandR आणि { $literal2 } उपलब्ध

linux.doctor.x11randrunavailablexcheckdisplayandxserverr = { $literal1 } RandR उपलब्ध नाही: { $error }; { $literal2 } आणि X सर्व्हरचा RandR सपोर्ट तपासा

linux.doctor.x11usingximagesrccapture = x11 ({ $literal1 } वापरून स्क्रीन घेणे)

linux.doctor.xcheckthatsystemdlogindisrunning = { $value1 }; { $literal1 } सुरू आहे याची खात्री करा

linux.doctor.xdgsessiontypenotsetwaylandor = { $literal1 } सेट नाही; { $literal2 } किंवा { $literal3 } आवश्यक आहे

linux.doctor.ximagesrcmissinginstallthegstreamergoodplugins = { $literal1 } नाही; { $literal2 } good plugins पॅकेज इंस्टॉल करा

linux.doctor.yourdesktopsessionisnttheoneinfrontofthes = तुमचे डेस्कटॉप सेशन समोरच्या स्क्रीनवर नाही; ते समोर येईपर्यंत स्क्रीन आणि ऑडिओ प्रतीक्षेत राहतील

linux.export.savingfromjournal = तुमच्या जर्नलमधून कॉपी सेव्ह करत आहे.

linux.folders.addfolder = फोल्डर जोडा

linux.folders.addfolderplus = + फोल्डर जोडा

linux.folders.allfolders = सर्व फोल्डर

linux.folders.alreadyadded = { $folder } आधीच जोडलेले आहे.

linux.folders.backfillstatus = जुने दिवस अलीकडच्या दिवसांनंतर प्रोसेस होतात. तुमच्या जर्नलमधील स्थिती पेजवर प्रगती पहा.

linux.folders.bringinmany = { $count } आयटम जर्नलमध्ये आणा

linux.folders.bringinolder = जुन्या फाइल आणा

linux.folders.bringinone = 1 आयटम जर्नलमध्ये आणा

linux.folders.cantreadmany = { $count } फाइल वाचता आल्या नाहीत.

linux.folders.cantreadone = 1 फाइल वाचता आली नाही.

linux.folders.checkingfolder = हे फोल्डर तपासत आहे…

linux.folders.chooseatleastone = जर्नलमध्ये आणण्यासाठी किमान एक प्रकार निवडा.

linux.folders.choosefolder = फोल्डर निवडा

linux.folders.cli = फोल्डर: { $state }

linux.folders.estdays = { $count ->
    [one] { $display } दिवस
   *[other] { $display } दिवस
}

linux.folders.estgloss = 5 मिनिटांच्या आत बदललेल्या फाइल एकाच भागात येतात. फक्त तपशील येणाऱ्या फाइलसाठी विचार खर्च होत नाहीत.

linux.folders.estheading = तुमच्या जर्नलमधील अंदाजित काम

linux.folders.estoffline = तुमचे जर्नल ऑफलाइन असताना जर्नलमधील कामाचा अंदाज उपलब्ध नाही. तुम्ही तरीही पुष्टी करू शकता आणि फाइल या कॉम्प्युटरवर प्रतीक्षेत राहतील.

linux.folders.estsegments = { $count ->
    [one] ~{ $display } भाग
   *[other] ~{ $display } भाग
}

linux.folders.estthoughts = { $count ->
    [one] ~{ $display } विचार
   *[other] ~{ $display } विचार
}

linux.folders.facetheading = पैलू (ऐच्छिक)

linux.folders.facethelpactive = या फोल्डरमधील नवीन भाग { $facet } मध्ये जातात.

linux.folders.facethelpnone = या फोल्डरमधील प्रत्येक भागात जोडण्यासाठी पैलू निवडा.

linux.folders.facethelpsetup = या फोल्डरमधील प्रत्येक भाग { $facet } मध्ये जातो.

linux.folders.facetjournalupdate = पैलू निवडण्यासाठी तुमचे जर्नल अपडेट करा.

linux.folders.facetnone = काहीही नाही

linux.folders.facetoffline = तुमचे जर्नल ऑफलाइन असताना पैलू उपलब्ध नाहीत.

linux.folders.facetunpaired = पैलू निवडण्यासाठी जर्नल कनेक्ट करा.

linux.folders.fallbackmany = { $count } फाइलचा कंटेंट जोडता आला नाही, त्यामुळे फक्त त्यांचा तपशील जर्नलमध्ये आला.

linux.folders.fallbackone = 1 फाइलचा कंटेंट जोडता आला नाही, त्यामुळे फक्त तिचा तपशील जर्नलमध्ये आला.

linux.folders.finishsetup = { $folder } चा सेटअप पूर्ण करा.

linux.folders.intro = हे चालू असताना, solstone ॲप तुम्ही निवडलेल्या फोल्डरमधील बदल घेते आणि 5 मिनिटांच्या भागांमध्ये तुमच्या जर्नलमध्ये जोडते.

linux.folders.journalupdate = जर्नल अपडेटची प्रतीक्षा आहे. बदल या कॉम्प्युटरवर प्रतीक्षेत आहेत.

linux.folders.kind.documents = दस्तऐवज

linux.folders.kind.documents.desc = PDF आणि मोठे दस्तऐवज. तासभर काहीही सेव्ह न झाल्यावर सुधारित आवृत्त्या जर्नलमध्ये येतात.

linux.folders.kind.notes = नोट्स

linux.folders.kind.notes.desc = Markdown आणि मजकूर नोट्स. तुम्ही बदल करता तसे बदल जर्नलमध्ये येतात.

linux.folders.kind.other = इतर फाइल (फक्त नावे आणि तपशील)

linux.folders.kind.other.desc = इंस्टॉलर, ऑडिओ, व्हिडिओ आणि इतर फाइल. फक्त नावे, आकार आणि फाइलचे तपशील येतात, फाइलमधील कंटेंट कधीही येत नाही.

linux.folders.kind.photos = फोटो

linux.folders.kind.photos.desc = फोटो आणि इतर इमेज.

linux.folders.kind.screenshots = स्क्रीनशॉट

linux.folders.kind.screenshots.desc = या फोल्डरमध्ये सेव्ह केलेले स्क्रीनशॉट.

linux.folders.kind.transcripts = ट्रान्सक्रिप्ट

linux.folders.kind.transcripts.desc = सबटायटल आणि सेव्ह केलेले ट्रान्सक्रिप्ट.

linux.folders.kindsgoingforward = या प्रकारांमधील बदल यापुढे लागू होतात. तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

linux.folders.label = फोल्डर

linux.folders.many = { $count } फोल्डर

linux.folders.missing = { $folder } आता या कॉम्प्युटरवर नाही.

linux.folders.mount.confirmaction = या माउंटवरून वाचा

linux.folders.mount.confirmempty = यामुळे solstone ॲपला या माउंट केलेल्या ड्राइव्हवरील या फोल्डरमधील तुमच्या निवडीशी जुळू शकणाऱ्या फाइल वाचता येतील (ज्या नेटवर्कवरून डाउनलोड होऊ शकतात) आणि जुळणाऱ्या फाइल तुमच्या जर्नलमध्ये जोडता येतील. तुम्ही निवडलेले प्रकार आणि कालावधी यांच्याशी जुळू शकणाऱ्याच फाइल एका वेळी थोड्या थोड्या वाचल्या जातात. फाइल तुमच्या जर्नलमध्ये येताच solstone ॲप तिची तात्पुरती कॉपी काढून टाकते, तर माउंटने स्वतः कॅशे केलेली कोणतीही कॉपी माउंट ती साफ करेपर्यंत राहते.

linux.folders.mount.confirmsize = { $count ->
    [one] यामुळे solstone ॲपला या माउंट केलेल्या ड्राइव्हवरील { $formatted } फाइल (सुमारे { $size }) वाचता येईल (जी नेटवर्कवरून डाउनलोड होऊ शकते) आणि जुळल्यास ती तुमच्या जर्नलमध्ये जोडता येईल. तुम्ही निवडलेले प्रकार आणि कालावधी यांच्याशी जुळू शकणाऱ्याच फाइल एका वेळी थोड्या थोड्या वाचल्या जातात. फाइल तुमच्या जर्नलमध्ये येताच solstone ॲप तिची तात्पुरती कॉपी काढून टाकते, तर माउंटने स्वतः कॅशे केलेली कोणतीही कॉपी माउंट ती साफ करेपर्यंत राहते.
   *[other] यामुळे solstone ॲपला या माउंट केलेल्या ड्राइव्हवरील { $formatted } फाइल (सुमारे { $size }) वाचता येतील (ज्या नेटवर्कवरून डाउनलोड होऊ शकतात) आणि जुळणाऱ्या फाइल तुमच्या जर्नलमध्ये जोडता येतील. तुम्ही निवडलेले प्रकार आणि कालावधी यांच्याशी जुळू शकणाऱ्याच फाइल एका वेळी थोड्या थोड्या वाचल्या जातात. फाइल तुमच्या जर्नलमध्ये येताच solstone ॲप प्रत्येक तात्पुरती कॉपी काढून टाकते, तर माउंटने स्वतः कॅशे केलेली कोणतीही कॉपी माउंट ती साफ करेपर्यंत राहते.
}

linux.folders.mount.confirmtitle = या माउंट केलेल्या ड्राइव्हवरील फाइल वाचायच्या का?

linux.folders.mount.heading = या माउंट केलेल्या ड्राइव्हवरील फाइल

linux.folders.mount.holdbackoff = { $count ->
    [one] वाचताना त्रुटी आल्यानंतर { $formatted } फाइल ({ $size }) पुन्हा प्रयत्न करण्याच्या प्रतीक्षेत आहे.
   *[other] वाचताना त्रुटी आल्यानंतर { $formatted } फाइल ({ $size }) पुन्हा प्रयत्न करण्याच्या प्रतीक्षेत आहेत.
}

linux.folders.mount.holdmetered = { $count ->
    [one] { $formatted } फाइल ({ $size }) मीटर न केलेल्या कनेक्शनच्या प्रतीक्षेत आहे.
   *[other] { $formatted } फाइल ({ $size }) मीटर न केलेल्या कनेक्शनच्या प्रतीक्षेत आहेत.
}

linux.folders.mount.holdpowersaver = { $count ->
    [one] { $formatted } फाइल ({ $size }) पॉवर सेव्हर बंद होण्याच्या प्रतीक्षेत आहे.
   *[other] { $formatted } फाइल ({ $size }) पॉवर सेव्हर बंद होण्याच्या प्रतीक्षेत आहेत.
}

linux.folders.mount.holdsleeping = { $count ->
    [one] { $formatted } फाइल ({ $size }) हा कॉम्प्युटर स्लीपमधून जागा होण्याच्या प्रतीक्षेत आहे.
   *[other] { $formatted } फाइल ({ $size }) हा कॉम्प्युटर स्लीपमधून जागा होण्याच्या प्रतीक्षेत आहेत.
}

linux.folders.mount.offnote = माउंट केलेल्या ड्राइव्हवरील फाइल वाचताना ती नेटवर्कवरून डाउनलोड होऊ शकते, त्यामुळे तुम्ही हे चालू करेपर्यंत solstone ॲप माउंटवरून फाइल वाचणे थांबवून ठेवते.

linux.folders.mount.onnote = तुम्ही निवडलेले प्रकार आणि कालावधी यांच्याशी जुळू शकणाऱ्याच फाइल एका वेळी थोड्या थोड्या वाचल्या जातात. माउंटने स्वतः कॅशे केलेली कोणतीही कॉपी माउंट ती साफ करेपर्यंत राहते.

linux.folders.mount.previewoff = { $count ->
    [one] या माउंट केलेल्या ड्राइव्हवरील { $formatted } फाइल ({ $size }) अजून येऊ शकत नाही, कारण त्यावरून वाचणे बंद आहे.
   *[other] या माउंट केलेल्या ड्राइव्हवरील { $formatted } फाइल ({ $size }) अजून येऊ शकत नाहीत, कारण त्यावरून वाचणे बंद आहे.
}

linux.folders.mount.previewon = { $count ->
    [one] या माउंट केलेल्या ड्राइव्हवरून वाचण्यासाठी { $formatted } फाइल ({ $size }) समाविष्ट आहे.
   *[other] या माउंट केलेल्या ड्राइव्हवरून वाचण्यासाठी { $formatted } फाइल ({ $size }) समाविष्ट आहेत.
}

linux.folders.mount.reading = { $count ->
    [one] या माउंट केलेल्या ड्राइव्हवरून { $formatted } फाइल ({ $size }) वाचत आहे.
   *[other] या माउंट केलेल्या ड्राइव्हवरून { $formatted } फाइल ({ $size }) वाचत आहे.
}

linux.folders.mount.toggle = या माउंट केलेल्या ड्राइव्हवरील फाइल वाचा

linux.folders.mount.waitingoff = { $count ->
    [one] { $formatted } फाइल ({ $size }) प्रतीक्षेत आहे, कारण या माउंट केलेल्या ड्राइव्हवरून वाचणे बंद आहे.
   *[other] { $formatted } फाइल ({ $size }) प्रतीक्षेत आहेत, कारण या माउंट केलेल्या ड्राइव्हवरून वाचणे बंद आहे.
}

linux.folders.needattentionmany = { $count } फोल्डरकडे लक्ष देण्याची गरज आहे

linux.folders.norepeat = तुमच्या जर्नलमध्ये आधीच असलेले आयटम पुन्हा आणले जात नाहीत.

linux.folders.nothinguntilconfirm = तुम्ही पुष्टी करेपर्यंत या फोल्डरमधून काहीही जर्नलमध्ये येत नाही.

linux.folders.off = हे फोल्डर बंद आहे. तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

linux.folders.oncount = { $count ->
    [one] { $count } चालू
   *[other] { $count } चालू
}

linux.folders.oneintro = हे चालू असताना, { $folder } मधील बदल solstone ॲप घेते आणि 5 मिनिटांच्या भागांमध्ये तुमच्या जर्नलमध्ये जोडते.

linux.folders.openfolder = { $folder } उघडा

linux.folders.otheroff = तुम्ही निवडलेले प्रकारच तुमच्या जर्नलमध्ये जातात. त्यांपैकी एखादी फाइल खूप मोठी असेल किंवा वाचता येत नसेल, तर फक्त तिचे नाव आणि तपशील जातात.

linux.folders.otheron = तुम्ही निवडलेल्या प्रकारांबाहेरच्या फाइलसाठी, न ओळखलेल्या फाइल प्रकारांसह, फक्त नावे आणि तपशील तुमच्या जर्नलमध्ये जातात. तुम्ही निवडलेल्या प्रकारांमधील ज्या फाइल खूप मोठ्या आहेत किंवा वाचता येत नाहीत, त्यांचीही फक्त नावे आणि तपशील येतात.

linux.folders.overlapbody = दोन्ही ठिकाणी असलेल्या फाइल तुमच्या जर्नलमध्ये दोनदा येऊ शकतात. तुम्ही दुसरे फोल्डर निवडू शकता किंवा तरीही हेच वापरू शकता.

linux.folders.overlapchoose = दुसरे फोल्डर निवडा

linux.folders.overlapfact.folder = तुमच्या { $name } फोल्डरशी ओव्हरलॅप होते.

linux.folders.overlapfact.obsidian = तुमच्या Obsidian vault शी ({ $name }) ओव्हरलॅप होते.

linux.folders.overlapfact.screenshots = तुमच्या स्क्रीनशॉट फोल्डर ({ $name }) शी ओव्हरलॅप होते.

linux.folders.overlapheading.folder = हे फोल्डर तुमच्या { $name } फोल्डरशी ओव्हरलॅप होते.

linux.folders.overlapheading.obsidian = हे फोल्डर तुमच्या Obsidian vault शी ({ $name }) ओव्हरलॅप होते.

linux.folders.overlapheading.screenshots = हे फोल्डर तुमच्या स्क्रीनशॉट फोल्डर ({ $name }) शी ओव्हरलॅप होते.

linux.folders.overlapoverride = तरीही हे फोल्डर वापरा

linux.folders.pageprogresscount = { $count ->
    [one] { $total } पैकी { $done } आयटम तुमच्या जर्नलमध्ये
   *[other] { $total } पैकी { $done } आयटम तुमच्या जर्नलमध्ये
}

linux.folders.pausedcomputer = बदल या कॉम्प्युटरवर प्रतीक्षेत आहेत.

linux.folders.pausedcount = { $count ->
    [one] { $count } पॉज केले
   *[other] { $count } पॉज केली
}

linux.folders.pausedfolder = तुम्ही या फोल्डरचे सिंक पॉज केले आहे. तुम्ही पुन्हा सुरू करेपर्यंत बदल या कॉम्प्युटरवर प्रतीक्षेत राहतात.

linux.folders.photos.chooseinjournal = काय यावे ते निवडा

linux.folders.photos.chooseolderinjournal = तुमच्या जर्नलमध्ये जुने फोटो निवडा

linux.folders.photos.exportgeneric = हे फोटो एक्सपोर्टसारखे दिसते. तपशिलासाठी तुमचे जर्नल उघडा.

linux.folders.photos.exporttakeout = हे Google Takeout एक्सपोर्टसारखे दिसते. तपशिलासाठी तुमचे जर्नल उघडा.

linux.folders.photos.futureonlynote = यापुढे जोडल्या जाणाऱ्या नवीन फोटोंना लागू होते. तुमच्या जर्नलमध्ये निवडण्यासाठी तुम्ही जुने फोटो स्कॅन केले नाहीत, तर ते जसे आहेत तसेच राहतात.

linux.folders.photos.heading = या फोल्डरमधील फोटो

linux.folders.photos.interpretation = हे कोणत्या प्रकारचे फोल्डर आहे

linux.folders.photos.interpretationnote = वैयक्तिक फोटो संग्रह असेल, तर तुमचे जर्नल या फोल्डरमधील तारीख असलेल्या फोटोंमधून निवड करू शकते. मिश्र फोल्डरमधील फोटो वगळले जातात. त्यांना तारीख असून सकारात्मक रेटिंग, कॅप्शन किंवा कीवर्ड असतील, किंवा तुम्ही ते तुमच्या जर्नलमध्ये समाविष्ट केले, तरच ते येतात.

linux.folders.photos.keeporiginals = मूळ फोटो फाइल ठेवा

linux.folders.photos.keeporiginalsnote = डीफॉल्टनुसार निवडलेल्या फोटोंच्या लहान कॉपी येतात. हे चालू केल्यावर यापुढे नव्याने निवडलेल्या फोटोंच्या मूळ फाइल (सपोर्ट असलेल्या फॉरमॅटमध्ये जास्तीत जास्त 64 MB) ठेवल्या जातात. तुमच्या जर्नलमध्ये आधीच असलेले फोटो जसे आहेत तसेच राहतात.

linux.folders.photos.mixed = मिश्र फोल्डर

linux.folders.photos.openjournal = तुमच्या जर्नलमध्ये उघडा

linux.folders.photos.personal = वैयक्तिक फोटो संग्रह

linux.folders.photos.scanolder = जुने फोटो स्कॅन करा

linux.folders.photos.setupintro = येथे काय आहे हे तुमचे जर्नल मोजू शकेल म्हणून solstone ॲप आधी फोटोचा तपशील स्कॅन करते. नवीन जुळणारे फोटो यापुढे येत राहतात आणि किती मागच्या दिवसांपर्यंत घ्यायचे ते तुम्ही तुमच्या जर्नलमध्ये निवडेपर्यंत जुने फोटो जसे आहेत तसेच राहतात.

linux.folders.photos.spanactivityonly = हा कालावधी या फोल्डरमधील इतर सर्व गोष्टींसाठी आहे. जुने फोटो जसे आहेत तसेच राहतात.

linux.folders.photos.status = { $count ->
    [one] { $selected } पैकी { $inJournal } निवडलेला फोटो तुमच्या जर्नलमध्ये
   *[other] { $selected } पैकी { $inJournal } निवडलेले फोटो तुमच्या जर्नलमध्ये
}

linux.folders.photos.statuschoose = स्कॅन पूर्ण झाले. संख्या पाहण्यासाठी आणि काय यावे ते निवडण्यासाठी तुमचे जर्नल उघडा.

linux.folders.photos.statusinjournal = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये
}

linux.folders.photos.statusnewonlyolder = नवीन फोटोंची प्रतीक्षा आहे. संख्या पाहण्यासाठी आणि जुने फोटो निवडण्यासाठी तुमचे जर्नल उघडा.

linux.folders.photos.statusnone = अजून एकही फोटो निवडलेला नाही.

linux.folders.photos.statusolderscanned = जुने फोटो स्कॅन झाले. संख्या पाहण्यासाठी आणि किती मागच्या दिवसांपर्यंत जायचे ते निवडण्यासाठी तुमचे जर्नल उघडा.

linux.folders.photos.statusoriginals = { $count ->
    [one] 1 मूळ फाइल निवडली
   *[other] { $display } मूळ फाइल निवडल्या
}

linux.folders.photos.statuspaused = फोटो निवड पॉज केली आहे. कोणतेही फोटो येत नाहीत.

linux.folders.photos.statusscanning = फोटोचा तपशील स्कॅन होत आहे… स्कॅन सुरू असताना कोणतेही फोटो येत नाहीत.

linux.folders.photos.statusscanpaused = फोटो स्कॅन पॉज केले आहे. तपशील स्कॅन करणे पूर्ण करण्यासाठी पुन्हा सुरू करा.

linux.folders.photos.statusundated = { $count ->
    [one] काढल्याची तारीख नसलेला 1 फोटो. तुमच्या जर्नलमध्ये तपासा.
   *[other] काढल्याची तारीख नसलेले { $display } फोटो. तुमच्या जर्नलमध्ये तपासा.
}

linux.folders.photos.statuswaitingnew = नवीन फोटोंची प्रतीक्षा आहे.

linux.folders.photos.unavailablecount = { $count ->
    [one] 1 फोटो उपलब्ध नाही
   *[other] { $display } फोटो उपलब्ध नाहीत
}

linux.folders.photos.useselection = तुमच्या जर्नलसह फोटो निवडा

linux.folders.photos.useselectionoff = आधीचे फोटो जसे आहेत तसेच राहतात. हे चालू केल्यावर ते फक्त यापुढे जोडल्या जाणाऱ्या नवीन फोटोंना लागू होते.

linux.folders.photos.useselectionon = पूर्ण फाइल वाचण्याआधी कोणते फोटो आणायचे हे तुमचे जर्नल निवडू शकेल, म्हणून solstone ॲप फोटोचा तपशील वाचते.

linux.folders.photos.waitingdevice = { $count ->
    [one] 1 फोटो या कॉम्प्युटरवर प्रतीक्षेत आहे
   *[other] { $display } फोटो या कॉम्प्युटरवर प्रतीक्षेत आहेत
}

linux.folders.preview = प्रीव्ह्यू

linux.folders.previewcontentcount = { $count ->
    [one] मजकुरासह { $display } फाइल ({ $size })
   *[other] मजकुरासह { $display } फाइल ({ $size })
}

linux.folders.previewfailed = आत काय आहे ते मोजण्यासाठी हे फोल्डर वाचता आले नाही.

linux.folders.previewmetacount = { $count ->
    [one] { $display } इतर फाइल (फक्त तपशील)
   *[other] { $display } इतर फाइल (फक्त तपशील)
}

linux.folders.previewspancount = { $count ->
    [one] { $display } आयटम · { $start } ते { $end }
   *[other] { $display } आयटम · { $start } ते { $end }
}

linux.folders.previewzero = 0 आधीचे आयटम निवडले

linux.folders.refused = solstone ॲप हे फोल्डर उघडू शकत नाही. दुसरे फोल्डर निवडा.

linux.folders.remove = फोल्डर काढून टाका

linux.folders.removebody = या फोल्डरमधून आणखी काहीही तुमच्या जर्नलमध्ये जाणार नाही. तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते आणि { $folder } मध्ये काहीही बदलत नाही.

linux.folders.removeheading = solstone ॲपमधून { $folder } काढून टाकायचे का?

linux.folders.scopenote = सबफोल्डर समाविष्ट आहेत. अपूर्ण डाउनलोड पूर्ण होईपर्यंत थांबतात; लपवलेल्या फाइल वगळल्या जातात.

linux.folders.software.confirmaction = ती आणा

linux.folders.software.confirmbody = त्यांमधील जे काही तुम्ही निवडलेले प्रकार आणि कालावधी यांच्याशी जुळेल ते तुमच्या जर्नलमध्ये जाईल. त्या हजारो फाइल असू शकतात आणि तुम्ही नंतर हे बंद केले तरी त्या तिथेच राहतात.

linux.folders.software.confirmtitle = सॉफ्टवेअर पॅकेज आणायची का?

linux.folders.software.heading = सॉफ्टवेअर पॅकेज

linux.folders.software.leftout = वगळलेली सॉफ्टवेअर पॅकेज

linux.folders.software.offnote = टूलकिट, कोड लायब्ररी आणि बिल्ड आउटपुट हे सहसा तुमचे स्वतःचे काम नसते, त्यामुळे तुम्ही हे चालू करेपर्यंत ते बाहेर राहतात.

linux.folders.software.onnote = टूलकिट, कोड लायब्ररी आणि बिल्ड आउटपुटही येतात, पण फक्त तुम्ही निवडलेले प्रकार आणि कालावधी यांच्याशी जुळणारेच.

linux.folders.software.showall = सर्व { $count } दाखवा

linux.folders.software.staysnote = तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

linux.folders.software.toggle = सॉफ्टवेअर पॅकेज आणा

linux.folders.startfromtoday = आजपासून सुरू करा

linux.folders.stays = तुम्ही फोल्डरमधून फाइल हटवली, पॉज केले किंवा हे बंद केले तरी तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते.

linux.folders.tileprogresscount = { $count ->
    [one] { $folder } · { $total } पैकी { $display } तुमच्या जर्नलमध्ये
   *[other] { $folder } · { $total } पैकी { $display } तुमच्या जर्नलमध्ये
}

linux.folders.two = { $first }, { $second }

linux.folders.unmounted = { $folder } आत्ता माउंट केलेले नाही.

linux.folders.unpaired = तुम्ही जर्नल कनेक्ट करेपर्यंत बदल या कॉम्प्युटरवर प्रतीक्षेत राहतात.

linux.folders.unreadable = { $folder } वाचता येत नाही.

linux.folders.waiting = { $count } सिंक होण्याच्या प्रतीक्षेत

linux.folders.whatcomesin = काय येते

linux.glow.close.a11y = ग्लो बंद करा

linux.glow.editor.placeholder.a11y = टाइप केलेला विचार

linux.glow.guide.desktop.body = व्हॉइस मोडमध्ये तुमचा मायक्रोफोन चालू असतो आणि तुम्ही जे शेअर करता ते थेट तुमच्या जर्नलमध्ये जाते. ग्लो तुमच्या जर्नलला तुमचा स्वतःचा आवाजही शिकवतात.

linux.glow.guide.desktop.cta = समजले

linux.glow.guide.desktop.title = ग्लो कसा काम करतो

linux.glow.guide.footer.desktop = टाइप करताना मायक्रोफोन म्यूट होतो. दुसऱ्या विंडोवर गेल्याने, मिनिमाइझ केल्याने किंवा स्क्रीन लॉक केल्यानेही ग्लो संपतो.

linux.glow.guide.motion.pause.a11y = ॲनिमेशन पॉज करा

linux.glow.guide.motion.play.a11y = ॲनिमेशन सुरू करा

linux.glow.guide.tile.finish.caption.winlinux = esc, Ctrl+W किंवा वर-उजवीकडे × वर माउस न्या

linux.glow.guide.tile.finish.title = पूर्ण करा

linux.glow.guide.tile.open.caption.linux = ॲपमध्ये Ctrl+G · सिस्टम ट्रे किंवा ग्लो सेटिंग्ज

linux.glow.guide.tile.open.title = ग्लो उघडा

linux.glow.guide.tile.type.caption.desktop = मधोमध क्लिक करा किंवा टाइप करायला सुरुवात करा

linux.glow.guide.tile.type.title = त्याऐवजी टाइप करा

linux.glow.guide.tile.voice.caption.winlinux = कडेला क्लिक करा किंवा Ctrl+Shift+M

linux.glow.guide.tile.voice.title = व्हॉइसवर परत जा

linux.glow.home.action.hint.desktop = तुमच्या जर्नलमध्ये बोलण्यासाठी किंवा टाइप करण्यासाठी खाजगी जागा उघडते

linux.glow.menu.item = ग्लो उघडा

linux.glow.mode.type.a11y = टाइपिंगवर स्विच करा

linux.glow.mode.voice.a11y = व्हॉइसवर स्विच करा

linux.glow.name = ग्लो

linux.glow.settings.guide.button = ग्लो कसा काम करतो ते दाखवा

linux.glow.settings.inputs.heading = इनपुट

linux.glow.settings.mic.default = सिस्टम डीफॉल्ट

linux.glow.settings.mic.label = मायक्रोफोन

linux.glow.settings.mic.listfailed = मायक्रोफोनची सूची मिळवता आली नाही

linux.glow.settings.mic.none = कोणताही मायक्रोफोन आढळला नाही

linux.glow.settings.mic.selectedmissing = { $name } कनेक्ट केलेले नाही

linux.glow.settings.savefailed = तुमच्या ग्लो सेटिंग्ज सेव्ह करता आल्या नाहीत. थोड्या वेळाने पुन्हा प्रयत्न करा.

linux.glow.settings.scene.garden = बाग

linux.glow.settings.scene.heading = दृश्य

linux.glow.settings.scene.stars = तारे

linux.glow.settings.sensitivity.heading = आवाजाची संवेदनशीलता

linux.glow.settings.sensitivity.help = हळू आवाजाला दृश्य किती तीव्रतेने प्रतिसाद देते.

linux.glow.settings.sensitivity.reset = 3x वर रीसेट करा

linux.glow.state.cantopenhere = ग्लो या कॉम्प्युटरवर अजून उघडू शकत नाही. कसे दुरुस्त करायचे ते पहा

linux.glow.state.miclost = मायक्रोफोन डिस्कनेक्ट झाला · टाइपिंगवर स्विच झाले

linux.glow.state.micmissing = कोणताही मायक्रोफोन आढळला नाही · फक्त टाइपिंग

linux.glow.state.micselectedmissing = निवडलेला मायक्रोफोन कनेक्ट केलेला नाही · फक्त टाइपिंग

linux.glow.state.micunavailable = मायक्रोफोन उपलब्ध नाही · फक्त टाइपिंग

linux.glow.state.nolock = ग्लो उघडू शकत नाही: स्क्रीन लॉक तपासता येत नाही. तपशील पहा

linux.glow.state.nolock.details = सपोर्टसाठी तपशील:

linux.glow.state.nolock.explain = तुम्ही स्क्रीन लॉक केल्यावर ग्लो बंद व्हावा, म्हणून ती लॉक आहे की नाही हे ॲपला कळते तेव्हाच तो उघडतो. या कॉम्प्युटरवर ॲपला ते कळू शकले नाही. मदतीसाठी { $url } ला भेट द्या.

linux.glow.state.nolock.notice = तुमची स्क्रीन लॉक आहे की नाही हे ॲपला कळू शकत नसल्याने ग्लो उघडू शकत नाही. तपशिलासाठी solstone ॲप उघडा आणि "ग्लो" निवडा.

linux.glow.state.notready = ग्लो या डिव्हाइसवर अजून तयार नाही. तुमच्या जर्नलमधून त्याचा सेटअप पूर्ण होणे अजून बाकी आहे.

linux.glow.state.notready.retry = पुन्हा प्रयत्न करा

linux.glow.state.openfailed = ग्लो आत्ता उघडता आला नाही. थोड्या वेळाने पुन्हा प्रयत्न करा.

linux.glow.state.savefailed.generic = ग्लो या डिव्हाइसवर सेव्ह करता आला नाही. थोड्या वेळाने पुन्हा प्रयत्न करा.

linux.glow.state.savefailed.storagefull = स्टोरेज भरल्यामुळे ग्लो सेव्ह करता आला नाही. या डिव्हाइसवर जागा मोकळी करा आणि पुन्हा प्रयत्न करा.

linux.glow.state.sendconflict = ग्लो तुमच्या जर्नलमध्ये जोडता आला नाही आणि या डिव्हाइसवरच राहिला.

linux.home.addmoresub = हा कॉम्प्युटर, तुमचे जर्नल, इंपोर्ट

linux.home.allpausedcount = { $count ->
    [one] पॉज केला ({ $display })
   *[other] पॉज केले ({ $display })
}

linux.home.allrunningcount = { $count ->
    [one] पार्श्वभूमीत सुरू ({ $display })
   *[other] पार्श्वभूमीत सुरू ({ $display })
}

linux.home.discoverynotnow = आत्ता नको

linux.home.discoveryobsidianheading = या कॉम्प्युटरवर आढळले: Obsidian

linux.home.discoveryobsidianmany = { $count ->
    [one] { $display } vault उपलब्ध आहे. तुमच्या जर्नलमध्ये नोट्स आणण्यासाठी एक निवडा.
   *[other] { $display } vault उपलब्ध आहेत. तुमच्या जर्नलमध्ये नोट्स आणण्यासाठी एक निवडा.
}

linux.home.discoveryobsidianone = { $vault } मधील नोट्स तुमच्या जर्नलमध्ये आणण्यासाठी Obsidian सेट अप करा.

linux.home.discoveryturnon = सेट अप करा

linux.home.pausedcount = { $count ->
    [one] { $display } पॉज केला
   *[other] { $display } पॉज केले
}

linux.home.runningcount = { $count ->
    [one] { $display } पार्श्वभूमीत सुरू
   *[other] { $display } पार्श्वभूमीत सुरू
}

linux.home.runningpausedpair = { $running }, { $paused }

linux.home.screenlockunseen = तुमची स्क्रीन लॉक आहे की नाही हे ॲपला कळू शकत नाही, त्यामुळे ती लॉक केल्याने डेटा घेणे थांबणार नाही: स्क्रीन, डेस्कटॉपवरील ॲक्टिव्हिटी किंवा ब्राउझर.

linux.home.tile.a11y.hint = ही टाइल उघडते

linux.home.tile.a11y.kind = टाइल

linux.home.tile.a11y.moved = { $count } पैकी { $position } क्रमांकावर हलवले

linux.home.tile.menu.earlier = आधी हलवा

linux.home.tile.menu.later = नंतर हलवा

linux.home.tile.menu.unpin = होमवरून काढून टाका

linux.home.tile.offline = कनेक्ट झाल्यावर उघडते

linux.home.tile.origin.agent = { $agent } ने तयार केलेली

linux.home.tile.origin.file = फाइलमधून जोडलेली

linux.home.tile.origin.record = @{ $handle } कडून

linux.home.tile.origin.record.nohandle = सार्वजनिक टाइल

linux.import.allhistory = तुमच्या जर्नलमधील सर्व इंपोर्ट इतिहास

linux.import.attention = लक्ष देण्याची गरज आहे

linux.import.cancel.a11y = { $name } रद्द करा

linux.import.cannotconvert = हे डिव्हाइस या फोटोचे रूपांतर करू शकत नाही

linux.import.checkingdetail = संपूर्ण फाइल तपासत आहे

linux.import.checkingfile = फाइल तपासत आहे

linux.import.delivered = तुमच्या जर्नलमध्ये पोहोचले

linux.import.discovery.a11ydismiss = { $name } डिसमिस करा

linux.import.discovery.a11yimport = { $name } इंपोर्ट करा

linux.import.discovery.a11yimportblogger = { $name } मधून Blogger इंपोर्ट करा

linux.import.discovery.a11yimportkeep = { $name } मधून Google Keep इंपोर्ट करा

linux.import.discovery.a11yimportkeepblogger = { $name } मधून Google Keep आणि Blogger इंपोर्ट करा

linux.import.discovery.a11yrecover = { $name } पुन्हा दाखवा

linux.import.discovery.a11yreveal = { $name } Files मध्ये दाखवा

linux.import.discovery.actioncancel = रद्द करा

linux.import.discovery.actioncheckagain = पुन्हा तपासा

linux.import.discovery.actioncheckanother = दुसरे फोल्डर तपासा…

linux.import.discovery.actioncheckdefault = { $folder } तपासा

linux.import.discovery.actionchecknow = आता तपासा

linux.import.discovery.actionchooseanother = दुसरे फोल्डर निवडा…

linux.import.discovery.actionchoosefolder = फोल्डर निवडा…

linux.import.discovery.actionchooselocal = लोकल फोल्डर निवडा…

linux.import.discovery.actionclose = निकाल बंद करा

linux.import.discovery.actiondismiss = डिसमिस करा

linux.import.discovery.actionimport = इंपोर्ट करा…

linux.import.discovery.actionimportblogger = Blogger इंपोर्ट करा…

linux.import.discovery.actionimportkeep = Google Keep इंपोर्ट करा…

linux.import.discovery.actionimportkeepblogger = Google Keep आणि Blogger इंपोर्ट करा…

linux.import.discovery.actionreveal = Files मध्ये दाखवा

linux.import.discovery.actionshowagain = पुन्हा दाखवा

linux.import.discovery.actionswitchrepeat = नियमित तपासणी { $folder } वर हलवा

linux.import.discovery.actiontryagain = पुन्हा प्रयत्न करा

linux.import.discovery.actionturnoff = बंद करा

linux.import.discovery.alldismissed = या तपासणीतील सर्व सुचवलेल्या गोष्टी डिसमिस केल्या आहेत.

linux.import.discovery.cancelled = तपासणी रद्द केली.

linux.import.discovery.checkedheader = { $folder } तपासले · { $when }

linux.import.discovery.checkingdetail = फाइलची नावे आणि लोकल ZIP फाइलमधील सूची वाचत आहे.

linux.import.discovery.checkingfolder = { $folder } तपासत आहे…

linux.import.discovery.confirmbtnentire = संपूर्ण फाइल इंपोर्ट करा

linux.import.discovery.confirmbtnfile = फाइल इंपोर्ट करा

linux.import.discovery.confirmbtnleave = येथेच राहू द्या

linux.import.discovery.confirmbtnsendentire = संपूर्ण फाइल पाठवा

linux.import.discovery.confirmdestination = ठिकाण

linux.import.discovery.confirmhealthsized = ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. काहीही जोडण्यापूर्वी तुम्हाला प्रीव्ह्यू पाहून पुष्टी करता यावी म्हणून तुमचे जर्नल ती एक तास ठेवते, आणि फेरी संपल्यावर अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmhealthunsized = ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. काहीही जोडण्यापूर्वी तुम्हाला प्रीव्ह्यू पाहून पुष्टी करता यावी म्हणून तुमचे जर्नल ती एक तास ठेवते, आणि फेरी संपल्यावर अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmmixedbloggersized = हा इंपोर्ट फक्त Blogger आणत असला तरी ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmmixedbloggerunsized = हा इंपोर्ट फक्त Blogger आणत असला तरी ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmmixedgeminisized = हा इंपोर्ट फक्त Gemini ॲक्टिव्हिटी आणत असला तरी ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते. तुमच्या जर्नलमध्ये Gemini साठी "मूळ फाइल ठेवा" चालू नसेल, तर इंपोर्ट पूर्ण होताच ते अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmmixedgeminiunsized = हा इंपोर्ट फक्त Gemini ॲक्टिव्हिटी आणत असला तरी ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते. तुमच्या जर्नलमध्ये Gemini साठी "मूळ फाइल ठेवा" चालू नसेल, तर इंपोर्ट पूर्ण होताच ते अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmmixedkeepbloggersized = हा इंपोर्ट फक्त Google Keep आणि Blogger आणत असला तरी ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmmixedkeepbloggerunsized = हा इंपोर्ट फक्त Google Keep आणि Blogger आणत असला तरी ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmmixedkeepsized = हा इंपोर्ट फक्त Google Keep आणत असला तरी ही संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmmixedkeepunsized = हा इंपोर्ट फक्त Google Keep आणत असला तरी ही संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmregularautoremovesized = ही { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmregularautoremoveunsized = ही फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmregularkeepablesized = ही { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते. तुमच्या जर्नलमध्ये या फॉरमॅटसाठी "मूळ फाइल ठेवा" चालू नसेल, तर इंपोर्ट पूर्ण होताच ते अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmregularkeepableunsized = ही फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. तुमचे जर्नल तिची तपासणी करते. तुमच्या जर्नलमध्ये या फॉरमॅटसाठी "मूळ फाइल ठेवा" चालू नसेल, तर इंपोर्ट पूर्ण होताच ते अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmwithphotosbloggersized = Google Photos सह संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Blogger आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmwithphotosbloggerunsized = Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Blogger आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmwithphotoskeepbloggersized = Google Photos सह संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणि Blogger आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmwithphotoskeepbloggerunsized = Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणि Blogger आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmwithphotoskeepsized = Google Photos सह संपूर्ण { $size } फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.confirmwithphotoskeepunsized = Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणतो, Google Photos कधीच नाही. तुमचे जर्नल तिची तपासणी करते आणि इंपोर्ट पूर्ण होताच अपलोड केलेली कॉपी आपोआप काढून टाकते.

linux.import.discovery.defermark = एक्सपोर्ट शोधण्याआधी तुमच्या जर्नलच्या खुणेची पुष्टी करा. तुम्ही अजूनही फाइल स्वतः निवडू शकता.

linux.import.discovery.deferoffline = आत्ता तुमच्या जर्नलशी संपर्क होत नाही, त्यामुळे ते कोणत्या एक्सपोर्ट फॉरमॅटला सपोर्ट करते याची पुष्टी हे ॲप करू शकत नाही. फाइल स्वतः निवडा किंवा कनेक्ट झाल्यावर पुन्हा प्रयत्न करा.

linux.import.discovery.deferunpaired = येथे एक्सपोर्ट शोधण्यासाठी जर्नल कनेक्ट करा. तुमचे जर्नल कोणत्या फॉरमॅटला सपोर्ट करते ते या ॲपला सांगते. तुम्ही अजूनही फाइल स्वतः निवडू शकता.

linux.import.discovery.deferunsupported = येथे सपोर्ट असलेले एक्सपोर्ट शोधण्यासाठी तुमचे जर्नल अपडेट करा. तुम्ही अजूनही फाइल स्वतः निवडू शकता.

linux.import.discovery.detailsb1 = फक्त तुम्ही निवडलेल्या फोल्डरमध्ये थेट असलेल्या फाइल आणि तेथील लोकल ZIP फाइलमधील सूची पाहते.

linux.import.discovery.detailsb2 = आतील कंटेंट कधीही वाचत नाही, आर्काइव्ह कधीही अनपॅक करत नाही आणि फाइलची नावे, पाथ किंवा जुळण्या या कॉम्प्युटरच्या बाहेर कधीही पाठवत नाही.

linux.import.discovery.detailsb3 = फक्त क्लाउडवर असलेल्या फाइल, सुरू असलेले डाउनलोड, लपवलेल्या फाइल, लिंक आणि एन्क्रिप्टेड किंवा न वाचता येणारे आर्काइव्ह वगळते.

linux.import.discovery.detailsb4 = तुमच्या सिंक होणाऱ्या फोल्डरपेक्षा वेगळे राहते; तपासणी बंद केल्याने त्यांवर काहीही परिणाम होत नाही.

linux.import.discovery.detailstoggle = तपासणी काय पाहते

linux.import.discovery.dismissedtoggle = डिसमिस केलेले ({ $count })

linux.import.discovery.emptyclean = { $folder } मध्ये कोणतेही सपोर्ट असलेले एक्सपोर्ट आढळले नाहीत.

linux.import.discovery.emptypartial = { $folder } मध्ये कोणतेही सपोर्ट असलेले एक्सपोर्ट आढळले नाहीत, पण काही आयटम तपासता आले नाहीत.

linux.import.discovery.heading = एक्सपोर्ट शोधा

linux.import.discovery.issueaccess = solstone ॲपला हा आयटम उघडता आला नाही. फोल्डरच्या परवानग्या तपासा किंवा दुसरे फोल्डर निवडा.

linux.import.discovery.issuechanged = शेवटच्या तपासणीनंतर या आयटममध्ये बदल झाला आहे. अपडेट केलेला तपशील पहा आणि पुन्हा निवडा.

linux.import.discovery.issuefailed = हा आयटम इंपोर्टसाठी तयार करता आला नाही. पुन्हा तपासा आणि आणखी एकदा प्रयत्न करा.

linux.import.discovery.issuegone = तो आयटम आता { $folder } मध्ये नाही. सूची रिफ्रेश करण्यासाठी पुन्हा तपासा.

linux.import.discovery.issueunavailable = या इंपोर्टसाठी तुमच्या जर्नलची पुष्टी करता आली नाही. तुमच्या जर्नलचे कनेक्शन तपासा आणि पुन्हा प्रयत्न करा.

linux.import.discovery.kindblogger = संभाव्य Blogger एक्सपोर्ट

linux.import.discovery.kindchat = संभाव्य चॅट एक्सपोर्ट

linux.import.discovery.kindenex = संभाव्य Evernote एक्सपोर्ट

linux.import.discovery.kindgemini = संभाव्य Gemini ॲक्टिव्हिटी एक्सपोर्ट

linux.import.discovery.kindhealth = संभाव्य Apple Health एक्सपोर्ट

linux.import.discovery.kindjournal = संभाव्य Apple Journal एक्सपोर्ट

linux.import.discovery.kindkeep = संभाव्य Google Keep एक्सपोर्ट

linux.import.discovery.kindkeepblogger = संभाव्य Google Keep आणि Blogger एक्सपोर्ट

linux.import.discovery.metasized = { $folder } · { $size } · { $date }

linux.import.discovery.metaunsized = { $folder } · { $date }

linux.import.discovery.mixedcaveatgemini = मिश्र ZIP · हे निवडल्याने संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते; तुमच्या जर्नलमध्ये Gemini साठी "मूळ फाइल ठेवा" चालू नसेल, तर काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

linux.import.discovery.mixedcaveatphotosdualblogger = फोटोंचे स्कॅनिंग संपूर्ण फाइल कॉपी न करता आहे तिथेच होते आणि फक्त संस्मरणीय फोटो जर्नलमध्ये येतात. Blogger इंपोर्ट करण्यासाठी Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते आणि फक्त Blogger येते.

linux.import.discovery.mixedcaveatphotosdualkeep = फोटोंचे स्कॅनिंग संपूर्ण फाइल कॉपी न करता आहे तिथेच होते आणि फक्त संस्मरणीय फोटो जर्नलमध्ये येतात. Google Keep इंपोर्ट करण्यासाठी Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते आणि फक्त Google Keep येते.

linux.import.discovery.mixedcaveatphotosdualkeepblogger = फोटोंचे स्कॅनिंग संपूर्ण फाइल कॉपी न करता आहे तिथेच होते आणि फक्त संस्मरणीय फोटो जर्नलमध्ये येतात. Google Keep आणि Blogger इंपोर्ट करण्यासाठी Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते आणि फक्त Google Keep आणि Blogger येतात.

linux.import.discovery.mixedcaveatphotosnotesblogger = मिश्र ZIP · तुम्ही हे निवडल्यास Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Blogger आणतो, Google Photos कधीच नाही, आणि काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

linux.import.discovery.mixedcaveatphotosnoteskeep = मिश्र ZIP · तुम्ही हे निवडल्यास Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणतो, Google Photos कधीच नाही, आणि काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

linux.import.discovery.mixedcaveatphotosnoteskeepblogger = मिश्र ZIP · तुम्ही हे निवडल्यास Google Photos सह संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते. हा इंपोर्ट फक्त Google Keep आणि Blogger आणतो, Google Photos कधीच नाही, आणि काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

linux.import.discovery.mixedcaveattakeout = मिश्र ZIP · हे निवडल्याने संपूर्ण फाइल इंपोर्ट प्रोसेसिंगसाठी तुमच्या जर्नलमध्ये जाते; काम झाल्यावर तुमचे जर्नल अपलोड केलेली कॉपी काढून टाकते.

linux.import.discovery.onetimeaccess = solstone ॲपला { $folder } उघडता आले नाही. फोल्डरच्या परवानग्या तपासा किंवा दुसरे फोल्डर निवडा.

linux.import.discovery.onetimecloudbody = या कॉम्प्युटरवरील दुसरे फोल्डर वापरून पहा किंवा एक्सपोर्ट फाइल स्वतः निवडा.

linux.import.discovery.onetimecloudheadline = solstone ॲप { $folder } तपासू शकत नाही

linux.import.discovery.otherheader = एकदाच तपासणी · { $folder }

linux.import.discovery.othersubnote = नियमित तपासणी { $repeatfolder } वर सुरू राहते.

linux.import.discovery.overlaponetime = "फोल्डर" मध्येही { $folder } सिंक होत आहे. येथे एक्सपोर्ट तपासणे वेगळे आहे आणि "फोल्डर" मधील सिंकवर त्याचा परिणाम होत नाही.

linux.import.discovery.overlaprepeat = "फोल्डर" मध्येही { $folder } सिंक होत आहे. येथे एक्सपोर्ट तपासणे वेगळे आहे; हे बंद केले तरी ते "फोल्डर" मध्ये सिंक होत राहते.

linux.import.discovery.oversizechip = खूप मोठी

linux.import.discovery.oversizedetailsized = { $size } · ही फाइल { $limit } या इंपोर्ट मर्यादेपेक्षा मोठी आहे. ती सेवा लहान एक्सपोर्ट देत असल्यास त्याऐवजी लहान एक्सपोर्टची विनंती करा.

linux.import.discovery.oversizedetailunsized = ही फाइल { $limit } या इंपोर्ट मर्यादेपेक्षा मोठी आहे. ती सेवा लहान एक्सपोर्ट देत असल्यास त्याऐवजी लहान एक्सपोर्टची विनंती करा.

linux.import.discovery.pausedaccessbody = आधीच्या सुचवलेल्या गोष्टी लपवल्या आहेत. तपासणी पुन्हा सुरू करण्यासाठी ॲक्सेस परत द्या किंवा दुसरे फोल्डर निवडा.

linux.import.discovery.pausedaccessheadline = तपासणी पॉज केली · solstone ॲपला { $folder } चा ॲक्सेस नाही

linux.import.discovery.pausedcloudbody = या कॉम्प्युटरवरील दुसरे फोल्डर वापरून पहा किंवा { $folder } मधील एक्सपोर्ट फाइल स्वतः निवडा.

linux.import.discovery.pausedcloudheadline = तपासणी पॉज केली · solstone ॲप { $folder } तपासू शकत नाही

linux.import.discovery.reasonblogger = ZIP सूची Blogger एक्सपोर्टशी जुळते.

linux.import.discovery.reasonchat = ZIP सूचीमध्ये conversations.json आहे. ते ChatGPT चे आहे की Claude चे हे तुमचे जर्नल ओळखते.

linux.import.discovery.reasonenex = .enex फाइल.

linux.import.discovery.reasongemini = ZIP सूची Gemini ॲक्टिव्हिटी एक्सपोर्टशी जुळते.

linux.import.discovery.reasonhealth = ZIP सूची Apple Health एक्सपोर्टशी जुळते.

linux.import.discovery.reasonjournalfolder = फोल्डर Apple Journal एक्सपोर्टच्या मांडणीशी जुळते.

linux.import.discovery.reasonjournalzip = ZIP सूची Apple Journal एक्सपोर्टशी जुळते.

linux.import.discovery.reasonkeep = ZIP सूची Google Keep एक्सपोर्टशी जुळते.

linux.import.discovery.reasonkeepblogger = ZIP सूची Google Keep आणि Blogger शी जुळते.

linux.import.discovery.reasonmixedblogger = ZIP सूची Blogger शी जुळते; सोबत इतर फाइलही आहेत.

linux.import.discovery.reasonmixedgemini = ZIP सूची Gemini ॲक्टिव्हिटीशी जुळते; सोबत इतर फाइलही आहेत.

linux.import.discovery.reasonmixedkeep = ZIP सूची Google Keep शी जुळते; सोबत इतर फाइलही आहेत.

linux.import.discovery.reasonmixedkeepblogger = ZIP सूची Google Keep आणि Blogger शी जुळते; सोबत इतर फाइलही आहेत.

linux.import.discovery.reasonphotosblogger = ZIP सूची Google Photos आणि Blogger शी जुळते.

linux.import.discovery.reasonphotoskeep = ZIP सूची Google Photos आणि Google Keep शी जुळते.

linux.import.discovery.reasonphotoskeepblogger = ZIP सूची Google Photos, Google Keep आणि Blogger शी जुळते.

linux.import.discovery.repeatactiveidle = { $folder } आपोआप तपासत आहे

linux.import.discovery.repeatmeta = शेवटचे तपासले { $when }

linux.import.discovery.repeatmetapartial = शेवटचे तपासले { $when } · काही आयटम वगळले

linux.import.discovery.repeatoptinempty = तुम्ही मागवलेला एक्सपोर्ट अजून आला नसेल, तर solstone ॲप सुरू होताना, हा कॉम्प्युटर पुन्हा जागा झाल्यावर, तुम्ही इंपोर्ट उघडता तेव्हा आणि ॲप सुरू असताना सुमारे दर 15 मिनिटांनी { $folder } पुन्हा तपासू शकते. नियमित तपासणी येथेही लोकल ZIP फाइलमधील सूची तपासते आणि नवीन एक्सपोर्ट आल्यावर इंपोर्टवर संख्या दाखवते.

linux.import.discovery.repeatoptinenable = { $folder } तपासत राहा

linux.import.discovery.repeatoptinheading = { $folder } तपासत राहायचे का?

linux.import.discovery.repeatoptinmatches = solstone ॲप सुरू होताना, हा कॉम्प्युटर पुन्हा जागा झाल्यावर, तुम्ही इंपोर्ट उघडता तेव्हा आणि ॲप सुरू असताना सुमारे दर 15 मिनिटांनी { $folder } पुन्हा तपासू शकते. नियमित तपासणी येथेही लोकल ZIP फाइलमधील सूची तपासते. या तपासणीचे निकाल तसेच राहतात; फक्त नंतर येणाऱ्या नवीन एक्सपोर्टची संख्या इंपोर्टवर दिसते.

linux.import.discovery.repeatoptinnotnow = आत्ता नको

linux.import.discovery.scopedefault = तुमचे जर्नल इंपोर्ट करू शकेल अशा एक्सपोर्टसाठी { $folder } तपासा. तपासणी फाइलची नावे आणि तेथील लोकल ZIP फाइलमधील सूची वाचते (इतर ZIP फाइलसह); आतील कंटेंट बंदच राहतो आणि तुम्ही एखादा आयटम निवडल्याशिवाय काहीही तुमच्या जर्नलमध्ये जात नाही.

linux.import.discovery.scopemanual = तुमचे जर्नल इंपोर्ट करू शकेल असे एक्सपोर्ट शोधण्यासाठी लोकल फोल्डर निवडा. तपासणी फाइलची नावे आणि तेथील लोकल ZIP फाइलमधील सूची वाचते (इतर ZIP फाइलसह); आतील कंटेंट बंदच राहतो आणि तुम्ही एखादा आयटम निवडल्याशिवाय काहीही तुमच्या जर्नलमध्ये जात नाही.

linux.import.discovery.skippedbody = solstone ॲप फक्त क्लाउडवर असलेल्या फाइल वगळते, म्हणजे काहीही आपोआप डाउनलोड होत नाही. सुरू असलेले डाउनलोड, लिंक, लपवलेले आयटम, एन्क्रिप्टेड किंवा न वाचता येणाऱ्या ZIP फाइल, सूचीच्या मर्यादेपलीकडील आर्काइव्ह आणि खूप मोठ्या फोल्डरने तपासणी मर्यादा गाठल्यास उरलेले आयटमही वगळते.

linux.import.discovery.skippedcounted = { $count ->
    [one] { $folder } मधील न तपासता आलेला { $count } आयटम वगळला.
   *[other] { $folder } मधील न तपासता आलेले { $count } आयटम वगळले.
}

linux.import.discovery.skippedlimit = { $folder } मधील काही आयटम तपासता आले नाहीत.

linux.import.discovery.skippedtoggle = काही आयटम का वगळले

linux.import.discovery.splitgap = { $count ->
    [one] भाग { $missing } येथे नाही आणि एकूण भागांची संख्या माहीत नाही. solstone ॲप भाग आपोआप एकत्र करत नाही.
   *[other] भाग { $missing } येथे नाहीत आणि एकूण भागांची संख्या माहीत नाही. solstone ॲप भाग आपोआप एकत्र करत नाही.
}

linux.import.discovery.splitguidance = नीट इंपोर्ट करण्यासाठी, फक्त तुम्हाला हव्या असलेल्या उत्पादनाचा लहान Google Takeout एक्सपोर्ट मागवा.

linux.import.discovery.splitheading = { $count ->
    [one] संभाव्य विभागलेला एक्सपोर्ट · { $count } भाग आढळला
   *[other] संभाव्य विभागलेला एक्सपोर्ट · { $count } भाग आढळले
}

linux.import.discovery.splitunknown = { $count ->
    [one] फक्त भाग { $parts } येथे आहे आणि एकूण भागांची संख्या माहीत नाही. solstone ॲप भाग आपोआप एकत्र करत नाही.
   *[other] फक्त भाग { $parts } येथे आहेत आणि एकूण भागांची संख्या माहीत नाही. solstone ॲप भाग आपोआप एकत्र करत नाही.
}

linux.import.discovery.stopped = { $folder } तपासणे थांबवले आणि त्याच्या सेव्ह केलेल्या सुचवलेल्या गोष्टी आणि डिसमिस केलेल्या नोंदी साफ केल्या. तुम्ही आधी निवडलेल्या इंपोर्टवर त्याचा परिणाम होत नाही.

linux.import.discovery.switchbody = { $oldfolder } तपासणे थांबेल आणि त्याच्या डिसमिसच्या सेव्ह केलेल्या नोंदी साफ होतील. तुम्ही आधी निवडलेल्या इंपोर्टवर त्याचा परिणाम होत नाही.

linux.import.discovery.switchconfirm = फोल्डर बदला

linux.import.discovery.switchheading = नियमित तपासणी { $newfolder } वर हलवायची का?

linux.import.discovery.switchkeep = { $oldfolder } ठेवा

linux.import.discovery.xdghome = या कॉम्प्युटरवर वेगळे Downloads फोल्डर सेट केलेले नाही. solstone ॲप तुमचे संपूर्ण होम फोल्डर तपासणार नाही; त्याऐवजी एखादे विशिष्ट फोल्डर निवडा.

linux.import.expired = मुदत संपली

linux.import.explanation = तुम्ही येथे निवडलेली किंवा या विंडोवर सोडलेली कोणतीही फाइल जोडते. ती काय आहे हे तुमचे जर्नल ओळखते.

linux.import.explanationnodrop = तुम्ही येथे निवडलेली कोणतीही फाइल जोडते. ती काय आहे हे तुमचे जर्नल ओळखते.

linux.import.filecount = { $count ->
    [one] { $count } फाइल
   *[other] { $count } फाइल
}

linux.import.filekind = तुमचे जर्नल या प्रकारची फाइल घेऊ शकत नाही

linux.import.filemissing = या डिव्हाइसवरील कॉपी गहाळ आहे

linux.import.filenotread = हे वाचता आले नाही. पुन्हा जोडा

linux.import.filetoolarge = ही तुमच्या जर्नलच्या मर्यादेपेक्षा मोठी आहे

linux.import.fileunreadable = या डिव्हाइसवरील कॉपी यापुढे वाचता येत नाही. ती काढून टाका आणि फाइल पुन्हा निवडा.

linux.import.held = आत्ता तुमच्या जर्नलमध्ये जात नाहीत. प्रत्येक ओळीवर कारण दिले आहे.

linux.import.integritymismatch = फाइल जशीच्या तशी पोहोचली नाही. ती पुन्हा पाठवून पहा.

linux.import.inyourjournalrel = तुमच्या जर्नलपर्यंत पोहोचले · { $when }

linux.import.journalrefusal = तुमचे जर्नल हे स्वीकारू शकले नाही.

linux.import.moreimports = आणखी इंपोर्ट

linux.import.moreimportssub = तुमच्या जर्नलमधील मार्गदर्शक, पर्याय आणि इंपोर्ट इतिहास

linux.import.namedrefusal = { $name }: { $reason }

linux.import.noroom = या डिव्हाइसवर पुरेशी जागा नाही

linux.import.nospacejournal = आत्ता या { $total } फाइलसाठी पुरेशी जागा नाही. तुमचे जर्नल असलेल्या ठिकाणी जागा मोकळी करा किंवा अपूर्ण इंपोर्ट रद्द करा आणि पुन्हा प्रयत्न करा.

linux.import.nothingwassaved = या डिव्हाइसवर काहीही सेव्ह केले नाही.

linux.import.nothingyet = अजून काही नाही.

linux.import.pairagain = तुमच्या जर्नलने हे डिव्हाइस स्वीकारणे थांबवले आहे. तुम्ही पुन्हा पेअर करेपर्यंत इंपोर्ट येथेच प्रतीक्षेत राहतात.

linux.import.paused = पॉज केले

linux.import.pauseddetail = { $total } पैकी { $sent } वर पॉज केले. तुमचे जर्नल तयार झाल्यावर येथूनच पुढे सुरू होईल.

linux.import.progressof = { $total } पैकी { $sent }

linux.import.progresspercent = { $total } पैकी { $sent } ({ $percent }%)

linux.import.progressqueued = { $count ->
    [one] { $total } पैकी { $sent } · आणखी { $count } प्रतीक्षेत
   *[other] { $total } पैकी { $sent } · आणखी { $count } प्रतीक्षेत
}

linux.import.readyinjournalcount = { $count ->
    [one] { $count } तुमच्या जर्नलमध्ये तयार
   *[other] { $count } तुमच्या जर्नलमध्ये तयार
}

linux.import.readytoreview = तपासण्यासाठी तयार

linux.import.recent.arrived.plain.a11y = { $name }, तुमच्या जर्नलपर्यंत पोहोचले, { $when }.

linux.import.recent.complete = इंपोर्ट पूर्ण झाला

linux.import.recent.complete.a11y = { $name }, इंपोर्ट पूर्ण झाला, { $when }. तुमच्या जर्नलमध्ये उघडा.

linux.import.recent.complete.plain.a11y = { $name }, इंपोर्ट पूर्ण झाला, { $when }.

linux.import.recent.complete.rel = इंपोर्ट पूर्ण झाला · { $when }

linux.import.recent.failed = इंपोर्ट अयशस्वी

linux.import.recent.failed.a11y = { $name }, इंपोर्ट अयशस्वी, { $when }. तुमच्या जर्नलमध्ये उघडा.

linux.import.recent.failed.plain.a11y = { $name }, इंपोर्ट अयशस्वी, { $when }.

linux.import.recent.failed.rel = इंपोर्ट अयशस्वी · { $when }

linux.import.recentrow.a11y = { $name }, तुमच्या जर्नलपर्यंत पोहोचले, { $when }. तुमच्या जर्नलमध्ये उघडा.

linux.import.remove.a11y = { $name } काढून टाका

linux.import.removeerror = हे काढून टाकता आले नाही. पुन्हा प्रयत्न करा.

linux.import.removereadytoreview = हे या डिव्हाइसवरील कॉपी काढून टाकते. तुम्ही टाकून देईपर्यंत किंवा मुदत संपेपर्यंत तुमच्या जर्नलमधील प्रतीक्षेतील कॉपी तिथेच राहते.

linux.import.resumingfrom = { $total } पैकी { $sent } पासून पुन्हा सुरू करत आहे

linux.import.reviewcount = { $count ->
    [one] { $count } तपासण्यासाठी तयार
   *[other] { $count } तपासण्यासाठी तयार
}

linux.import.reviewdetail = तुमच्या जर्नलमध्ये सेव्ह केले. सुरू करण्यासाठी प्रीव्ह्यू पहा आणि पुष्टी करा.

linux.import.reviewdetailhour = तुमच्या जर्नलमध्ये सेव्ह केले आहे. तुमचे जर्नल प्रतीक्षेतील कॉपी काढून टाकण्यापूर्वी एका तासाच्या आत तपासा.

linux.import.reviewexpireddetail = तुमच्या जर्नलमधील प्रतीक्षेत असलेल्या कॉपीची मुदत संपली. या डिव्हाइसवर फाइल अजून आहे.

linux.import.reviewinjournal = तुमच्या जर्नलमध्ये तपासा

linux.import.reviewinjournal.a11y = तुमच्या जर्नलमध्ये { $name } तपासा

linux.import.saved = या डिव्हाइसवर सेव्ह केले: { $count }

linux.import.saving = या डिव्हाइसवर सेव्ह करत आहे: { $total } पैकी { $saved }

linux.import.sendagain = तपासण्यासाठी पुन्हा पाठवा

linux.import.sendagain.a11y = { $name } तपासण्यासाठी पुन्हा पाठवा

linux.import.sending = पाठवत आहे

linux.import.sendingellipsis = तुमच्या जर्नलमध्ये पाठवत आहे…

linux.import.sendingtojournal = तुमच्या जर्नलमध्ये पाठवत आहे.

linux.import.sizebytes = { $size } B

linux.import.sizegb = { $size } GB

linux.import.sizekb = { $size } KB

linux.import.sizemb = { $size } MB

linux.import.stageddays = { $count ->
    [one] { $display } दिवस तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
   *[other] { $display } दिवस तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
}

linux.import.stagedfallback = तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.

linux.import.stagedfile = { $file } तुमच्या जर्नलमध्ये तपासण्यासाठी तयार आहे.

linux.import.stagedthoughts = { $count ->
    [one] { $display } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
   *[other] { $display } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
}

linux.import.stagedthoughtsdays = { $thoughts ->
    [one] { $days ->
        [one] { $daysDisplay } दिवसातील { $thoughtsDisplay } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
       *[other] { $daysDisplay } दिवसांतील { $thoughtsDisplay } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
    }
   *[other] { $days ->
        [one] { $daysDisplay } दिवसातील { $thoughtsDisplay } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
       *[other] { $daysDisplay } दिवसांतील { $thoughtsDisplay } विचार तुमच्या जर्नलमध्ये तपासण्यासाठी तयार.
    }
}

linux.import.statusneedsyou = इंपोर्टकडे लक्ष देण्याची गरज आहे

linux.import.statusneedsyousub = कारण पाहण्यासाठी इंपोर्ट उघडा.

linux.import.statusreadytoreview = { $count ->
    [one] { $display } इंपोर्ट तपासण्यासाठी तयार
   *[other] { $display } इंपोर्ट तपासण्यासाठी तयार
}

linux.import.statusreadytoreviewsub = तपासण्यासाठी आणि सुरू करण्यासाठी इंपोर्ट उघडा.

linux.import.statusrow.a11y = इंपोर्ट, { $detail }.

linux.import.steperror = ही पायरी पूर्ण करता आली नाही. पुन्हा प्रयत्न करा.

linux.import.storeerror = या कॉम्प्युटरवरील इंपोर्ट वाचता आले नाहीत. काहीही काढून टाकलेले नाही.

linux.import.tile.a11y = इंपोर्ट, { $state }. { $detail }.

linux.import.tilediscovery = { $count ->
    [one] { $count } संभाव्य एक्सपोर्ट
   *[other] { $count } संभाव्य एक्सपोर्ट
}

linux.import.tilediscoverya11y = { $count ->
    [one] इंपोर्ट, { $count } संभाव्य एक्सपोर्ट
   *[other] इंपोर्ट, { $count } संभाव्य एक्सपोर्ट
}

linux.import.trynow.a11y = { $name } साठी आता प्रयत्न करा

linux.import.uploadexpired = तुमच्या जर्नलकडे हा अपूर्ण इंपोर्ट आता नाही. सुरुवातीपासून सुरू करण्यासाठी पुन्हा प्रयत्न करा.

linux.import.waitforjournal = तुम्ही जर्नल कनेक्ट करेपर्यंत इंपोर्ट या डिव्हाइसवर प्रतीक्षेत राहतात.

linux.import.waitformark = तुम्ही तुमच्या जर्नलच्या खुणेची पुष्टी करेपर्यंत इंपोर्ट प्रतीक्षेत राहतात.

linux.import.waitforupdate = तुमचे जर्नल अपडेट होईपर्यंत इंपोर्ट प्रतीक्षेत राहतात.

linux.import.waiting = प्रतीक्षेत

linux.import.waitingcount = { $count ->
    [one] { $count } प्रतीक्षेत
   *[other] { $count } प्रतीक्षेत
}

linux.import.waitingdetail = तुमच्या जर्नलमध्ये जाण्याच्या प्रतीक्षेत

linux.import.waitingforjournal = तुमच्या जर्नलमध्ये जाण्याच्या प्रतीक्षेत.

linux.import.waitingforjournalshort = तुमच्या जर्नलच्या प्रतीक्षेत

linux.import.waitingforyourreview = तुमच्या तपासणीच्या प्रतीक्षेत

linux.import.waitingreconnect = तुमचे जर्नल पुन्हा कनेक्ट होण्याच्या प्रतीक्षेत.

linux.journalmark.journal = जर्नल: { $value1 }·{ $value2 }

linux.journalmark.journaljournal = जर्नल: तुमचे जर्नल

linux.journalmark.journalnotpaired = जर्नल: पेअर केलेले नाही

linux.journalmark.journalsmarkunavailableright = तुमच्या जर्नलची खूण: आत्ता उपलब्ध नाही

linux.journalmark.markwordsyougavedon = तुम्ही दिलेले खुणेचे शब्द जर्नलच्या खुणेशी जुळत नाहीत, त्यामुळे हा कॉम्प्युटर पेअर झालेला नाही. शब्द तपासा, तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा पेअर करा.

linux.journalmark.markwordsyougavedon2 = तुम्ही दिलेले खुणेचे शब्द जर्नलच्या खुणेशी जुळत नाहीत.

linux.journalmark.notchangedcurrentpairingstays = काहीही बदललेले नाही. तुमचे सध्याचे पेअरिंग वापरात राहील. या कॉम्प्युटरने ठेवलेले काहीही या लिंकने त्या जर्नलमध्ये गेले नाही.

linux.journalmark.notpairedgetfreshpairing = पेअर केलेले नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि हा कॉम्प्युटर पेअर करा.

linux.journalmark.pairingcancelledcurrentpairingstays = पेअरिंग रद्द झाले. तुमचे सध्याचे पेअरिंग वापरात राहील.

linux.journalmark.pairingcancelledgetfreshpairing = पेअरिंग रद्द झाले. तयार झाल्यावर तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा पेअर करा.

linux.journalmark.pastepairinglinkfromjournal = तुमच्या जर्नलमधील पेअरिंग लिंक पेस्ट करा, मग Enter दाबा:{ $ws1 }

linux.journalmark.setupfailedpairinglinkwas = सेटअप अयशस्वी: पेअरिंग लिंक वैध नव्हती.

linux.journalmark.yousaidthismarkdoesn = तुमच्या जर्नलवर दिसणाऱ्या खुणेशी ही खूण जुळत नाही असे तुम्ही सांगितले आहे, त्यामुळे हा कॉम्प्युटर पेअर झालेला नाही. तुम्ही चुकीची लिंक पेस्ट केली असेल किंवा काहीतरी बरोबर नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि पुन्हा पेअर करा, किंवा { $literal1 } वर ईमेल पाठवा, आम्ही मदत करू.

linux.metadata.autostartcomment = तुम्ही ॲपसोबत जे शेअर करता ते solstone ॲप घेते आणि ते सर्व तुमच्या जर्नलमध्ये जाते

linux.metadata.autostartname = solstone ॲप

linux.metadata.gnomedescription = { $command } साठी डेस्कटॉपवरील ॲक्टिव्हिटी हेल्पर

linux.metadata.gnomename = solstone ॲक्टिव्हिटी हेल्पर

linux.metadata.kwindescription = { $command } साठी KWin ॲक्टिव्हिटी हेल्पर

linux.metadata.kwinname = solstone ॲक्टिव्हिटी हेल्पर

linux.metadata.name = solstone

linux.metadata.packagedescription = Linux साठी solstone ॲप. तुम्ही ॲपसोबत जी स्क्रीन आणि ऑडिओ शेअर करता ते हे घेते आणि ते सर्व तुमच्या जर्नलमध्ये जाते.

linux.metadata.packagesummary = Linux साठी solstone ॲप: तुम्ही जे शेअर करता ते तुमच्या जर्नलमध्ये जाते

linux.metadata.service = Linux साठी solstone ॲप

linux.notification.copied = कॉपी केले

linux.notification.screenelementsmissing = स्क्रीन घेणे सुरू होऊ शकत नाही: { $literal1 } मध्ये { $elements } नाही. तुमच्या पॅकेज मॅनेजरने { $literal1 } { $literal2 }, good आणि base प्लगइन इंस्टॉल करा, मग स्क्रीन पेजवर "पुन्हा प्रयत्न करा" निवडा.

linux.notification.screenelementsmissingx11 = स्क्रीन घेणे सुरू होऊ शकत नाही: { $literal1 } मध्ये { $elements } नाही. तुमच्या पॅकेज मॅनेजरने { $literal1 } good आणि base प्लगइन इंस्टॉल करा, मग स्क्रीन पेजवर "पुन्हा प्रयत्न करा" निवडा.

linux.pair.abandon = पेअरिंग सुरुवातीपासून सुरू करायचे का?

linux.pair.abandonbody = पुन्हा सुरुवात केल्याने इथले हे अपूर्ण पेअरिंग साफ होते. तुम्हाला तुमच्या जर्नलमधून नवीन लिंक लागेल.

linux.pair.alreadypaired = हा कॉम्प्युटर आधीच पेअर केलेला आहे. तुमचे सध्याचे पेअरिंग बदललेले नाही.

linux.pair.cancel = रद्द करा

linux.pair.checking = कनेक्शन तपासत आहे…

linux.pair.cleared = या कॉम्प्युटरवरील अपूर्ण पेअरिंग साफ केले. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या.

linux.pair.compare = दोन्ही चित्रे, त्यांचे रंग आणि कोन आणि दोन्ही शब्द तुमच्या जर्नलच्या नेटवर्क व्ह्यूमधील खुणेशी ताडून पहा.

linux.pair.connected = तुमच्या जर्नलशी कनेक्ट झाले

linux.pair.continue = पुढे सुरू ठेवा

linux.pair.details = पूर्ण खूण

linux.pair.disconnect = हा कॉम्प्युटर डिस्कनेक्ट करा

linux.pair.disconnectbody = तुमच्या जर्नलपर्यंत जे आधीच पोहोचले आहे ते तेथेच राहते. या कॉम्प्युटरवरून आणखी काहीही तुमच्या जर्नलमध्ये जात नाही आणि प्रतीक्षेत असलेले सर्व तुम्ही पुढे पेअर कराल त्या जर्नलमध्ये जाईल. तुम्ही तेथून काढून टाकेपर्यंत तुमचे जर्नल हा कॉम्प्युटर अजूनही सूचीत दाखवू शकते.

linux.pair.disconnectfailed = हा कॉम्प्युटर डिस्कनेक्ट करणे पूर्ण करता आले नाही. solstone ॲप रीस्टार्ट करा आणि तुमचे पेअरिंग तपासा.

linux.pair.disconnectfirst = हा कॉम्प्युटर आधीच पेअर केलेला आहे. नवीन जर्नल पेअर करण्यासाठी आधी हा कॉम्प्युटर डिस्कनेक्ट करा. तुमचे सध्याचे पेअरिंग बदललेले नाही.

linux.pair.disconnecttitle = हा कॉम्प्युटर डिस्कनेक्ट करायचा का?

linux.pair.ended = हे पेअरिंग संपले आहे

linux.pair.endedbody = तुमच्या जर्नलशी कनेक्ट करण्यासाठी या डिव्हाइसला नवीन पेअरिंगची गरज आहे.

linux.pair.incompatible = या कॉम्प्युटरवर आधीच सेव्ह केलेले पेअरिंग आहे, जे येथे बदलता येत नाही. तुमचे सध्याचे पेअरिंग बदललेले नाही.

linux.pair.incomplete = खुणेसाठी दोन्ही रंग, चित्रे आणि कोन, त्यानंतर दोन्ही शब्द आवश्यक आहेत.

linux.pair.insecurerelay = ही लिंक HTTPS शिवाय रिले पत्ता वापरते. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या.

linux.pair.intact = तुमचे सध्याचे पेअरिंग बदललेले नाही.

linux.pair.interrupted = तुम्ही खूण तपासण्याआधीच पेअरिंग थांबले. तुमच्या जर्नलमधून नवीन लिंक उघडा.

linux.pair.invalid = ही पेअरिंग लिंक काम करणार नाही. तुमच्या जर्नलमधून नवीन लिंक घ्या.

linux.pair.keep = हा प्रयत्न ठेवा

linux.pair.keeppaired = पेअर केलेले ठेवा

linux.pair.link = नवीन लिंक वापरा

linux.pair.local = या कॉम्प्युटरवरील जर्नलशी पेअर करायचे का?

linux.pair.localcheck = पेअर करण्याआधी तुमच्या जर्नलच्या नेटवर्क व्ह्यूमधील खूण तपासा.

linux.pair.localfail = या कॉम्प्युटरवरील जर्नल पडताळता आले नाही. त्याच कॉम्प्युटर खात्यात तुमचे जर्नल उघडा आणि पुन्हा प्रयत्न करा.

linux.pair.localmismatch = या कॉम्प्युटरवरील जर्नल पेअरिंग लिंकशी जुळत नाही. तुमच्या जर्नलमधून पुन्हा सुरुवात करा.

linux.pair.mismatch = खुणा जुळत नाहीत. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या.

linux.pair.nothingtoclear = साफ करण्यासाठी कोणतेही अपूर्ण पेअरिंग नाही.

linux.pair.onemorestepcheckyourjournalsmarkyourjournal = आणखी एक पायरी: तुमच्या जर्नलची खूण तपासा.{ $ws1 }{ $ws2 }तुमच्या जर्नलची खूण: { $spoken }{ $ws1 }{ $ws1 }तुमचे जर्नल त्याच्या नेटवर्क व्ह्यूमध्ये हीच खूण दाखवते. ती अगदी अचूक जुळली पाहिजे.{ $ws1 }हे तुमच्या जर्नलशी जुळते का? { $literal3 } किंवा { $literal4 } टाइप करा:{ $ws1 }

linux.pair.onemorestepcheckyourjournalsmarkyourjournal2 = आणखी एक पायरी: तुमच्या जर्नलची खूण तपासा.{ $ws1 }{ $ws2 }तुमच्या जर्नलची खूण: आत्ता उपलब्ध नाही{ $ws1 }{ $ws1 }पडताळता आले नाही.{ $ws1 }हा कॉम्प्युटर तुमच्या जर्नलची खूण तयार करू शकला नाही, त्यामुळे तुलना करण्यासाठी काही नाही. लिंक तुमच्या जर्नलमधूनच आली आहे याची खात्री असेल तरच { $literal3 } टाइप करा.{ $ws1 }तरीही पेअर करण्यासाठी { $literal3 } किंवा थांबवण्यासाठी { $literal4 } टाइप करा:{ $ws1 }

linux.pair.pairingcancellednothingthiscomputerhaskeptwen = पेअरिंग रद्द झाले. या कॉम्प्युटरने ठेवलेले काहीही या लिंकने त्या जर्नलमध्ये गेले नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि तयार झाल्यावर सेटअप पुन्हा चालवा.

linux.pair.pending = तुमची प्रगती या डिव्हाइसवर आहे. पेअरिंग पूर्ण करण्यासाठी पुन्हा प्रयत्न करा.

linux.pair.restart = पेअरिंग सुरुवातीपासून सुरू करा

linux.pair.retained = तुमचे पेअरिंग अजूनही या डिव्हाइसवर आहे. तुमचे जर्नल सुरू आहे याची खात्री करा आणि पुन्हा प्रयत्न करा.

linux.pair.stopapp = ही कमांड चालवण्याआधी solstone ॲप थांबवा आणि नंतर पुन्हा सुरू करा.

linux.pair.storage = या कॉम्प्युटरवरील पेअरिंगचा तपशील वाचता किंवा सेव्ह करता आला नाही.

linux.pair.terminal = तुमच्या जर्नलच्या नेटवर्क व्ह्यूमधील पूर्ण खूण टाका. तुम्ही फक्त शब्द आणि संख्या क्रमाने, मध्ये स्पेस देऊन टाइप करू शकता.

linux.pair.themarkwordsyougavedontmatchthejournalsma = तुम्ही दिलेले खुणेचे शब्द जर्नलच्या खुणेशी जुळत नाहीत, त्यामुळे हा कॉम्प्युटर पेअर झालेला नाही आणि त्याने ठेवलेले काहीही या लिंकने त्या जर्नलमध्ये गेले नाही. शब्द तपासा, तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि सेटअप पुन्हा चालवा.

linux.pair.thiscomputercouldntworkoutthejournalsmarks = हा कॉम्प्युटर जर्नलची खूण तयार करू शकला नाही, त्यामुळे तुम्ही दिलेले शब्द जुळवता येत नाहीत. हा कॉम्प्युटर पेअर झालेला नाही आणि त्याने ठेवलेले काहीही या लिंकने त्या जर्नलमध्ये गेले नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि स्वतः ठरवण्यासाठी टर्मिनलमध्ये सेटअप चालवा.

linux.pair.thiscomputercouldntworkoutthejournalsmarks2 = हा कॉम्प्युटर जर्नलची खूण तयार करू शकला नाही, त्यामुळे तुम्ही दिलेले शब्द जुळवता येत नाहीत. तुम्ही तुमच्या जर्नलच्या खुणेची पुष्टी करण्याची प्रतीक्षा आहे. तुम्ही करेपर्यंत प्रतीक्षेतील काहीही तुमच्या जर्नलमध्ये जात नाही. स्वतः ठरवण्यासाठी टर्मिनलमध्ये { $literal1 } चालवा.

linux.pair.unfinished = पेअरिंगची पुष्टी झालेली नाही

linux.pair.unknown = कनेक्शन पडताळता आले नाही

linux.pair.unreadable = तुमच्या जर्नलची खूण दाखवता आली नाही. पेअर करण्यापूर्वी पुन्हा प्रयत्न करा.

linux.pair.whenyourereadyrunsolstonelinuxconfirm = तयार झाल्यावर हे चालवा: { $literal1 }

linux.pair.yousaidthismarkdoesntmatchtheoneyourjourna = तुमच्या जर्नलवर दिसणाऱ्या खुणेशी ही खूण जुळत नाही असे तुम्ही सांगितले आहे, त्यामुळे हा कॉम्प्युटर पेअर झालेला नाही आणि त्याने ठेवलेले काहीही या लिंकने त्या जर्नलमध्ये गेले नाही. तुम्ही चुकीची लिंक पेस्ट केली असेल किंवा काहीतरी बरोबर नाही. तुमच्या जर्नलमधून नवीन पेअरिंग लिंक घ्या आणि सेटअप पुन्हा चालवा, किंवा { $literal1 } वर ईमेल पाठवा, आम्ही मदत करू.

linux.panel.couldnotreachthedesktoptocheckwhatitneeds = काय आवश्यक आहे हे तपासण्यासाठी डेस्कटॉपशी संपर्क होऊ शकला नाही

linux.panel.couldnotreachthesolstoneappx = solstone ॲपशी संपर्क होऊ शकला नाही: { $reason }

linux.panel.couldnotreachthisdesktoptofindoutwhatitnee = काय आवश्यक आहे हे शोधण्यासाठी या डेस्कटॉपशी संपर्क होऊ शकला नाही.

linux.panel.donethepaneliconisinyourpanelnow = पूर्ण झाले. पॅनल आयकन आता तुमच्या पॅनलमध्ये आहे.

linux.panel.dontaskagain = पुन्हा विचारू नका

linux.panel.erroractivityhelperassetsdirectorynotfound = त्रुटी: ॲक्टिव्हिटी हेल्पर फाइलची डिरेक्टरी आढळली नाही

linux.panel.errorfailedtocopygnomeactivityhelperx = त्रुटी: { $literal1 } ॲक्टिव्हिटी हेल्पर कॉपी करता आला नाही: { $err }

linux.panel.errorfailedtocopykwinactivityhelperx = त्रुटी: { $literal1 } ॲक्टिव्हिटी हेल्पर कॉपी करता आला नाही: { $err }

linux.panel.errornoactivityhelperassetsfoundinx = त्रुटी: { $source } मध्ये ॲक्टिव्हिटी हेल्पर फाइल आढळल्या नाहीत

linux.panel.gnomegaveananswerwedonotknowx = { $literal1 } कडून अपरिचित उत्तर आले: { $other }

linux.panel.gnomeinstalledtheextensionbutcouldnotturnit = { $literal1 } ने एक्सटेंशन इंस्टॉल केले, पण ते चालू करता आले नाही

linux.panel.gnomeissetnottoloadextensionssothepanelico = { $literal1 } एक्सटेंशन लोड न करण्यासाठी सेट केले आहे, त्यामुळे पॅनल आयकन या मार्गाने परत येऊ शकत नाही

linux.panel.gnomeneedsoneextensionbeforethepaneliconcan = पॅनल आयकन दिसण्यासाठी { $literal1 } ला एका एक्सटेंशनची गरज आहे. त्या आयकनवरच पॉज आणि पुन्हा सुरू करण्याचे पर्याय असतात.

linux.panel.gnometooktheextensionbutthepaneliconhasnot = { $literal1 } ने एक्सटेंशन स्वीकारले, पण पॅनल आयकन दिसलेला नाही. तो कुठे अडकला हे पाहण्यासाठी { $literal2 } doctor चालवा.

linux.panel.gnometooktheextensionbutthepaneliconhasnot2 = { $literal1 } ने एक्सटेंशन स्वीकारले, पण पॅनल आयकन अजून दिसलेला नाही. थोडा वेळ थांबा, मग हे चालवा: { $literal2 } doctor

linux.panel.gnomewillaskyoutoconfirmacceptittoaddthep = { $literal1 } तुम्हाला पुष्टी करण्यास सांगेल. पॅनल आयकन एक्सटेंशन जोडण्यासाठी ते स्वीकारा.

linux.panel.gnomewouldnotturntheextensionon = { $literal1 } ने एक्सटेंशन चालू केले नाही

linux.panel.installedactivityhelperassetstouserdatadirect = ॲक्टिव्हिटी हेल्पर फाइल युजर डेटा डिरेक्टरीमध्ये इंस्टॉल केल्या.

linux.panel.logoutandbackinthenrunthisagain = लॉग आउट करून पुन्हा लॉग इन करा, मग हे पुन्हा चालवा.

linux.panel.nochangeyoucanrunthisagainanytime = काहीही बदललेले नाही. तुम्ही हे कधीही पुन्हा चालवू शकता.

linux.panel.noinstalledappindicatorextensiontoturnon = चालू करण्यासाठी कोणतेही AppIndicator एक्सटेंशन इंस्टॉल नाही

linux.panel.noteyoumustexplicitlyenabletheextensionorscr = सूचना: तुम्ही तुमच्या डेस्कटॉप सेशनमध्ये एक्सटेंशन किंवा स्क्रिप्ट स्वतः चालू करणे आवश्यक आहे.

linux.panel.nothingherecansetupapanelicononthisdesktop = या डेस्कटॉपवर पॅनल आयकन सेट अप करू शकेल असे येथे काहीही नाही.

linux.panel.nothingtodo = काहीही करायचे नाही.

linux.panel.nothingtosetuphere = येथे सेट अप करण्यासाठी काहीही नाही.

linux.panel.notnow = आत्ता नको

linux.panel.notrunning = solstone ॲप सुरू नाही, त्यामुळे पॉज किंवा पुन्हा सुरू करण्यासाठी काहीही नाही.

linux.panel.pausedforminutes = { $count ->
    [one] { $count } मिनिटासाठी पॉज केले. लवकर संपवण्यासाठी { $literal1 } resume चालवा.
   *[other] { $count } मिनिटांसाठी पॉज केले. लवकर संपवण्यासाठी { $literal1 } resume चालवा.
}

linux.panel.pausedrunsolstonelinuxresumewhenyouwantitba = पॉज केले. पुन्हा सुरू हवे तेव्हा { $literal1 } resume चालवा.

linux.panel.setitup = सेट अप करा

linux.panel.solstoneapp = solstone ॲप

linux.panel.thedownloadedextensioncouldnotbeunpacked = डाउनलोड केलेले एक्सटेंशन अनपॅक करता आले नाही

linux.panel.theextensioncouldnotbedownloadedcheckthenetw = एक्सटेंशन डाउनलोड करता आले नाही; नेटवर्क कनेक्शन तपासा

linux.panel.thegnomeextensionisalreadyonifthepanelicon = { $literal1 } एक्सटेंशन आधीच चालू आहे. पॅनल आयकन अजूनही दिसत नसल्यास, लॉग आउट करून पुन्हा लॉग इन करा.

linux.panel.thegnomeextensionisinstalledbutturnedoffturn = { $literal1 } एक्सटेंशन इंस्टॉल आहे, पण बंद आहे. आत्ता चालू करत आहे.

linux.panel.thepaneliconextensionisinstalledbutgnomehas = पॅनल आयकन एक्सटेंशन इंस्टॉल आहे, पण { $literal1 } ने ते अजून घेतलेले नाही.

linux.panel.thepaneliconextensionisinstalledlogoutandba = पॅनल आयकन एक्सटेंशन इंस्टॉल आहे. लॉग आउट करून पुन्हा लॉग इन करा, मग { $literal1 } पुन्हा चालवा.

linux.panel.thepaneliconisalreadyavailableonthisdesktop = पॅनल आयकन या डेस्कटॉपवर आधीच उपलब्ध आहे.

linux.panel.thepaneliconisnotsetupx = पॅनल आयकन सेट अप केलेला नाही: { $reason }

linux.panel.thepaneliconisreadypauseandresumeareinthe = पॅनल आयकन तयार आहे. पॉज आणि पुन्हा सुरू करण्याचे पर्याय आता पॅनलमध्ये आहेत.

linux.panel.thesolstoneappisnotrunningsothereisnothing = solstone ॲप सुरू नाही, त्यामुळे पॉज किंवा पुन्हा सुरू करण्यासाठी काहीही नाही.

linux.panel.thisdesktopdoesnotallowextensionstobeinstall = हा डेस्कटॉप एक्सटेंशन इंस्टॉल करू देत नाही

linux.panelicon.resumed = पुन्हा सुरू केले.

linux.pill.refusedwaitingcount = { $count ->
    [one] पुन्हा पेअर करा · { $count } प्रतीक्षेत
   *[other] पुन्हा पेअर करा · { $count } प्रतीक्षेत
}

linux.pill.syncingcount = { $count ->
    [one] { $count } सिंक होत आहे
   *[other] { $count } सिंक होत आहेत
}

linux.pill.syncinglinger = सिंक होत आहे

linux.pill.waitingcount = { $count ->
    [one] { $count } प्रतीक्षेत
   *[other] { $count } प्रतीक्षेत
}

linux.pill.waitingunconfirmed = सिंक होण्याच्या प्रतीक्षेत

linux.screenshots.bringcount = { $count ->
    [one] 1 स्क्रीनशॉट जर्नलमध्ये आणा
   *[other] { $formatted } स्क्रीनशॉट जर्नलमध्ये आणा
}

linux.screenshots.missinggeneric = स्क्रीनशॉट फोल्डर आता या कॉम्प्युटरवर नाही.

linux.screenshots.refusedcount = { $count ->
    [one] 1 स्क्रीनशॉट येऊ शकत नाही, त्यामुळे तो फोल्डरमध्येच राहतो.
   *[other] { $formatted } स्क्रीनशॉट येऊ शकत नाहीत, त्यामुळे ते फोल्डरमध्येच राहतात.
}

linux.screenshots.total = { $count ->
    [one] 1 स्क्रीनशॉट
   *[other] { $formatted } स्क्रीनशॉट
}

linux.screenshots.unreadable = { $folder } वाचता येत नाही.

linux.screenshots.unreadablecount = { $count ->
    [one] 1 स्क्रीनशॉट वाचता आला नाही.
   *[other] { $formatted } स्क्रीनशॉट वाचता आले नाहीत.
}

linux.screenshots.unreadablegeneric = स्क्रीनशॉट फोल्डर वाचता येत नाही.

linux.service.currentexecutablehasnoparentdirectory = सध्याच्या एक्झिक्युटेबल फाइलला वरची डिरेक्टरी नाही

linux.service.errorremovingxx = { $value1 } काढून टाकताना त्रुटी: { $error }

linux.service.errorwritingservicefilesx = सर्व्हिस फाइल लिहिताना त्रुटी: { $error }

linux.service.homeisnotsetcannotlocateuserservicefiles = HOME सेट नाही; खात्याच्या सर्व्हिस फाइल शोधता येत नाहीत

linux.service.invalidservicepid = अवैध सर्व्हिस PID

linux.service.keepsrunningafterlogout = लॉग आउट केल्यानंतरही solstone ॲप सुरू राहते आणि हा कॉम्प्युटर सुरू होताच सुरू होते. त्यासाठी, त्याने तुमच्या खात्यासाठी lingering चालू केले आहे, त्यामुळे तुमच्या इतर पार्श्वभूमीतील सर्व्हिसही सुरू राहतात. lingering बंद करण्यासाठी: { $literal1 }

linux.service.loginstartunchanged = लॉग इन केल्यावर सुरू करणे बदलता आले नाही.

linux.service.loginstartunchangeddetail = लॉग इन केल्यावर सुरू करणे बदलता आले नाही: { $error }. { $literal1 } ने तपासा किंवा { $literal2 } ला भेट द्या.

linux.service.removed = { $value1 } काढून टाकले

linux.service.servicepidunavailable = सर्व्हिस PID उपलब्ध नाही

linux.service.servicerestartfailedx = सर्व्हिस रीस्टार्ट अयशस्वी: { $error }

linux.service.stopsafterlogout = या कॉम्प्युटरवरून लॉग आउट केल्यावर solstone ॲप थांबते आणि रीस्टार्ट केल्यानंतर तुम्ही लॉग इन करेपर्यंत बंद राहते. ते सुरू ठेवण्यासाठी: { $literal1 }

linux.service.systemctlcouldnotrestartsolstonelinuxservicex = systemctl ला { $literal1 }.service रीस्टार्ट करता आले नाही:{ $ws2 }{ $value1 }

linux.service.systemctlnotfound = systemctl आढळले नाही

linux.service.systemctlstopfailed = systemctl थांबवणे अयशस्वी

linux.service.warningcouldnotremoveerror = चेतावणी: { $value1 } काढून टाकता आले नाही: { $error }

linux.service.warningcouldnotremoveeverybrowserregistration = चेतावणी: प्रत्येक ब्राउझरची नावनोंदणी काढून टाकता आली नाही: { $error }

linux.service.warningcouldnotwriteeverybrowserregistrationx = चेतावणी: प्रत्येक ब्राउझरची नावनोंदणी लिहिता आली नाही: { $error }

linux.service.warningsystemctlenablenowfailedrunsystemctlus = चेतावणी: systemctl enable --now अयशस्वी; त्रुटी पाहण्यासाठी '{ $literal1 }' चालवा

linux.service.warningsystemctlenablenowfailedxrunsystemctl = चेतावणी: systemctl enable --now अयशस्वी: { $error }; systemd उपलब्ध झाल्यावर '{ $literal1 }' चालवा

linux.service.warningsystemctlstartfailedrunsystemctluserst = चेतावणी: systemctl start अयशस्वी; त्रुटी पाहण्यासाठी '{ $literal1 }' चालवा

linux.service.warningsystemctlstartfailedxrunsystemctluser = चेतावणी: systemctl start अयशस्वी: { $error }; systemd उपलब्ध झाल्यावर '{ $literal1 }' चालवा

linux.service.warningsystemctlxfailedrunsystemctluserxtoi = चेतावणी: systemctl { $operation } अयशस्वी; त्रुटी पाहण्यासाठी '{ $literal1 } { $operation }' चालवा

linux.service.warningsystemctlxfailedxrunsystemctluserxaf = चेतावणी: systemctl { $operation } अयशस्वी: { $error }; systemd उपलब्ध झाल्यावर '{ $literal1 } { $operation }' चालवा

linux.service.wrotex = { $value1 } लिहिले

linux.shared.cli.versionlastknown = { $value1 } (शेवटचे माहीत असलेले)

linux.shared.copy.connected = कनेक्ट झाले

linux.shared.copy.status = स्थिती

linux.shared.copy.yourjournalshowsthissamemarkinitsnetworkapp = तुमच्या जर्नलच्या नेटवर्क व्ह्यूमध्ये हीच खूण दिसते. ती तंतोतंत जुळली पाहिजे.

linux.shared.health.unknown = अज्ञात

linux.shared.pair.confirmcantaskyouaboutyourjournalsmarkhere = confirm तुम्हाला तुमच्या जर्नलच्या खुणेविषयी येथे विचारू शकत नाही. ते टर्मिनलमध्ये चालवा किंवा --mark "word word" सह खुणेचे दोन शब्द द्या.

linux.shared.pair.couldntverify = पडताळता आले नाही.

linux.shared.pair.doesthismatchyourjournaltypeyesorno = हे तुमच्या जर्नलशी जुळते का? { $literal1 } किंवा { $literal2 } टाइप करा:{ $ws3 }

linux.shared.pair.givethetwowordsofyourjournalsmarklikemark = तुमच्या जर्नलच्या खुणेचे दोन शब्द द्या, जसे { $literal1 }.

linux.shared.pair.notpaired = पेअर केलेले नाही.

linux.shared.pair.setupcantaskyouaboutyourjournalsmarkherer = setup तुम्हाला तुमच्या जर्नलच्या खुणेविषयी येथे विचारू शकत नाही. ते टर्मिनलमध्ये चालवा किंवा --mark "word word" सह खुणेचे दोन शब्द द्या.

linux.shared.pair.thetwowordsofthemarkyourjournalsnetworkapp = तुमच्या जर्नलच्या नेटवर्क व्ह्यूमध्ये दिसणाऱ्या खुणेचे दोन शब्द. विचारण्यासाठी टर्मिनल नसल्यास आवश्यक.

linux.shared.pair.typecontinuetopairanywayorcanceltostop = तरीही पेअर करण्यासाठी { $literal1 } किंवा थांबवण्यासाठी { $literal2 } टाइप करा:{ $ws3 }

linux.shared.pair.waitingforyoutoconfirmyourjournalsmarknothi = तुम्ही तुमच्या जर्नलच्या खुणेची पुष्टी करण्याची प्रतीक्षा आहे. तुम्ही करेपर्यंत प्रतीक्षेतील काहीही तुमच्या जर्नलमध्ये जात नाही.

linux.shared.pair.yourjournalsmarkisalreadyconfirmednothingto = तुमच्या जर्नलच्या खुणेची आधीच पुष्टी झाली आहे. काहीही करायचे नाही.

linux.shared.tray.offline = ऑफलाइन

linux.sharedsources.also = इतरत्रही आहे

linux.sharedsources.cli = Obsidian: { $state }

linux.sharedsources.many = { $count } इतर डिव्हाइसवरून

linux.sharedsources.one = दुसऱ्या डिव्हाइसवरून

linux.sharedsources.pair = { $first } · { $second }

linux.shell.activitystillon = ॲक्टिव्हिटी अजूनही चालू आहे.

linux.shell.afternoon = नमस्कार

linux.shell.amountsince = { $date } पासून { $total }

linux.shell.attention = लक्ष देण्याची गरज आहे

linux.shell.browserroomfull = आत्ता आणखी ब्राउझर पेजसाठी जागा नाही.

linux.shell.browserunavailable = आत्ता ब्राउझर पेज सुरू होऊ शकत नाहीत.

linux.shell.checking = तपासत आहे…

linux.shell.evening = शुभ संध्याकाळ

linux.shell.hourcount = { $count ->
    [one] { $display } तास
   *[other] { $display } तास
}

linux.shell.hoursago = { $count ->
    [one] { $display } तासापूर्वी
   *[other] { $display } तासांपूर्वी
}

linux.shell.intakeunreadable = किती डेटा घेतला आहे याची नोंद वाचता आली नाही.

linux.shell.itemcount = { $count ->
    [one] { $display } आयटम
   *[other] { $display } आयटम
}

linux.shell.lateafternoon = नमस्कार

linux.shell.lessthanminute = एका मिनिटापेक्षा कमी

linux.shell.lessthanminuteleft = पॉज केले, एका मिनिटापेक्षा कमी वेळ बाकी

linux.shell.minutecount = { $count ->
    [one] { $display } मिनिट
   *[other] { $display } मिनिटे
}

linux.shell.minutesago = { $minutes } मि पूर्वी

linux.shell.month.april = एप्रिल

linux.shell.month.august = ऑगस्ट

linux.shell.month.december = डिसेंबर

linux.shell.month.february = फेब्रुवारी

linux.shell.month.january = जानेवारी

linux.shell.month.july = जुलै

linux.shell.month.june = जून

linux.shell.month.march = मार्च

linux.shell.month.may = मे

linux.shell.month.november = नोव्हेंबर

linux.shell.month.october = ऑक्टोबर

linux.shell.month.september = सप्टेंबर

linux.shell.monthday = { $day } { $month }

linux.shell.monthdayyear = { $day } { $month }, { $year }

linux.shell.morning = सुप्रभात

linux.shell.notecount = { $count ->
    [one] { $display } नोट
   *[other] { $display } नोट्स
}

linux.shell.pagecount = { $count ->
    [one] { $display } पेज
   *[other] { $display } पेज
}

linux.shell.pauseminutesleft = { $count ->
    [one] पॉज केले, { $count } मि बाकी
   *[other] पॉज केले, { $count } मि बाकी
}

linux.shell.readytosetup = सेट अप करण्यासाठी तयार

linux.shell.screenactivityfailed = डेस्कटॉपवरील ॲक्टिव्हिटी सेव्ह करता आली नाही.

linux.shell.screenmissingplugin = { $literal1 } प्लगइन गहाळ आहे.

linux.shell.screensharingnotallowed = स्क्रीन शेअरिंगला अनुमती दिली नव्हती.

linux.shell.screenshotcount = { $count ->
    [one] { $display } स्क्रीनशॉट
   *[other] { $display } स्क्रीनशॉट
}

linux.shell.screenstartfailed = स्क्रीन घेणे सुरू करता आले नाही.

linux.shell.settingup = सेट अप होत आहे

linux.shell.terminalrestarting = टर्मिनल घेणे सुरू राहू शकले नाही.

linux.shell.terminaltmuxmissing = { $literal1 } आढळले नाही.

linux.shell.terminalunavailable = आत्ता टर्मिनल सेशन सुरू होऊ शकत नाहीत.

linux.shell.terminalwaitinglegacy = solstone for { $literal1 } अजूनही इंस्टॉल आहे.

linux.shell.tileneedsattention = { $source }: लक्ष देण्याची गरज आहे

linux.shell.untilresume = तुम्ही पुन्हा सुरू करेपर्यंत पॉज केले

linux.shell.withactivity = ॲक्टिव्हिटीसह

linux.shell.withaudio = ऑडिओसह

linux.shell.withaudioactivity = ऑडिओ आणि ॲक्टिव्हिटीसह

linux.shell.yesterday = काल

linux.state.stoppedbyanerrorrestarting = त्रुटीमुळे थांबले, रीस्टार्ट होत आहे

linux.state.terminalisoff = टर्मिनल बंद आहे

linux.state.terminalrunning = सुरू आहे

linux.state.tmuxnotfound = { $literal1 } आढळले नाही

linux.state.waitingsolstonefortmuxisstillinstalled = प्रतीक्षेत: solstone for { $literal1 } अजूनही इंस्टॉल आहे. ते येथे हलवण्यासाठी ॲपमध्ये टर्मिनल चालू करा किंवा `{ $literal2 } terminal on` चालवा

linux.status.browsernobrowserconnected = ब्राउझर: कोणताही ब्राउझर कनेक्ट नाही

linux.status.browserthesolstoneappisnotrunning = ब्राउझर: solstone ॲप सुरू नाही

linux.status.heldoldestdays = { $count ->
    [one] सर्वात जुना { $count } दि
   *[other] सर्वात जुना { $count } दि
}

linux.status.heldsegments = { $count ->
    [one] रोखून ठेवलेला: { $count } भाग पाठवला नाही
   *[other] रोखून ठेवलेले: { $count } भाग पाठवले नाहीत
}

linux.status.heldsummary = { $held }, { $oldest }

linux.status.pausedsononewpagesaretaken = { $ws1 }पॉज केले आहे, त्यामुळे कोणतीही नवीन पेज घेतली जात नाहीत

linux.status.theroomforbrowserpagesonthis = { $ws1 }या कॉम्प्युटरवरील ब्राउझर पेजची जागा भरली आहे, त्यामुळे काही पेज तुमच्या जर्नलमध्ये जाईपर्यंत नवीन पेज घेतली जात नाहीत

linux.sync.checkingjournal = जर्नल तपासत आहे...

linux.sync.checkingx = { $day } तपासत आहे...

linux.sync.probefailednextinxs = { $count ->
    [one] कनेक्शन चाचणी अयशस्वी, पुढची चाचणी { $count } सेकंदाने
   *[other] कनेक्शन चाचणी अयशस्वी, पुढची चाचणी { $count } सेकंदांनी
}

linux.sync.probingjournal = जर्नलची कनेक्शन चाचणी घेत आहे...

linux.sync.syncing = सिंक होत आहे...

linux.sync.uploadingx = { $segment-key } अपलोड होत आहे

linux.sync.xsuntilprobe = { $count ->
    [one] कनेक्शन चाचणीला { $count } सेकंद बाकी
   *[other] कनेक्शन चाचणीला { $count } सेकंद बाकी
}

linux.synchealth.ifyourecentlyresetjournal = तुम्ही अलीकडेच तुमचे जर्नल रीसेट केले असल्यास, हे डिव्हाइस पुन्हा पेअर करा.

linux.synchealth.thisislesscertainthan = हे थेट कनेक्शनइतके खात्रीशीर नाही.

linux.technical.delete = हटवा

linux.technical.heldnote = या कॉम्प्युटरवर रोखून ठेवलेले आयटम पोहोचवता किंवा पूर्ण करता आले नाहीत. नाकारलेले आयटम ॲप स्वतःच पुन्हा पाठवण्याचा प्रयत्न करते. फक्त एखादा आयटम ठेवायचा नसेल तरच तो येथे हटवा.

linux.technical.removeconfirm = हा रोखून ठेवलेला आयटम या कॉम्प्युटरवरून हटवायचा का? हे पूर्ववत करता येत नाही.

linux.technical.removefailed = आत्ता तो आयटम हटवता आला नाही. थोड्या वेळाने पुन्हा प्रयत्न करा.

linux.technical.removing = हटवत आहे…

linux.terminal.control.bringold = प्रतीक्षेत असलेले आणत आहे

linux.terminal.control.confirmationsolstoneappisnt = { $confirmation } solstone ॲप सुरू नाही; ते सुरू झाल्यावर हे लागू होईल.

linux.terminal.control.couldnotmovesolstonetmux = solstone for { $literal1 } येथे हलवता आले नाही: { $error }

linux.terminal.control.couldnotreachsolstoneapp = solstone ॲपशी संपर्क होऊ शकला नाही: { $error }

linux.terminal.control.couldnotrecordmoveyet = हस्तांतरणाची नोंद अजून करता आली नाही: { $error }

linux.terminal.control.couldnotsavethaterror = ते सेव्ह करता आले नाही: { $error }

linux.terminal.control.couldntusefolder = { $ws1 }{ $folder } वापरता आले नाही: त्यातील काहीतरी वाचता आले नाही

linux.terminal.control.couldntusefoldererror = { $ws1 }{ $folder } वापरता आले नाही: { $error } (तपशील { $record } मध्ये; मदत: { $literal1 })

linux.terminal.control.finishing = पूर्ण करत आहे

linux.terminal.control.ignoredsettingkey = { $ws1 }वगळलेले सेटिंग: { $key }

linux.terminal.control.isoff = टर्मिनल बंद आहे.

linux.terminal.control.ison = टर्मिनल चालू आहे.

linux.terminal.control.morethanoneoldpairing = { $ws1 }एकापेक्षा जास्त जुनी पेअरिंग: { $value1 }

linux.terminal.control.moving = solstone for tmux येथे हलवत आहे.

linux.terminal.control.movingsolstonetmuxneedsok = solstone for { $literal1 } हलवण्यासाठी तुमची संमती आवश्यक आहे. हे टर्मिनलमध्ये चालवा किंवा `terminal adopt-{ $literal1 }` ला --yes जोडा.

linux.terminal.control.movingsolstonetmuxphase = { $ws1 }solstone for { $literal2 } हलवत आहे: { $phase }

linux.terminal.control.newterminalhistory = { $ws1 }येथून नवीन टर्मिनल इतिहास सुरू आणि तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते

linux.terminal.control.newterminalhistoryfromhere = { $ws1 }येथून नवीन टर्मिनल इतिहास सुरू आणि तुमच्या जर्नलमध्ये जे आधीच आहे ते तसेच राहते ({ $reason })

linux.terminal.control.nosolstonetmuxmove = हलवण्यासाठी कोणतेही solstone for { $literal1 } नाही.

linux.terminal.control.oldsegmentsheldcount = { $count ->
    [one] { $ws1 }{ $count } जुना भाग रोखून ठेवला आहे
   *[other] { $ws1 }{ $count } जुने भाग रोखून ठेवले आहेत
}

linux.terminal.control.problem = { $ws1 }समस्या: { $value1 }

linux.terminal.control.recordmovingsolstonetmuxcan = solstone for { $literal1 } हलवल्याची नोंद वाचता येत नाही: { $value1 }. सपोर्टशी संपर्क साधा आणि ती हटवू नका.

linux.terminal.control.screenaudiorestartappafter = स्क्रीन आणि ऑडिओ: येथे तुमच्या डेस्कटॉपवर लॉग इन केल्यावर ॲप रीस्टार्ट करा

linux.terminal.control.screenisoff = स्क्रीन, ऑडिओ आणि डेस्कटॉपवरील ॲक्टिव्हिटी बंद आहेत.

linux.terminal.control.screenison = स्क्रीन, ऑडिओ आणि डेस्कटॉपवरील ॲक्टिव्हिटी चालू आहेत.

linux.terminal.control.screenoffstatus = स्क्रीन, ऑडिओ आणि डेस्कटॉपवरील ॲक्टिव्हिटी: बंद

linux.terminal.control.segmentsheldcount = { $count ->
    [one] { $ws1 }{ $count } भाग रोखून ठेवला
   *[other] { $ws1 }{ $count } भाग रोखून ठेवले
}

linux.terminal.control.segmentsunfinishedcount = { $count ->
    [one] { $ws1 }{ $count } अपूर्ण भाग टर्मिनल पुन्हा सुरू होण्याच्या प्रतीक्षेत
   *[other] { $ws1 }{ $count } अपूर्ण भाग टर्मिनल पुन्हा सुरू होण्याच्या प्रतीक्षेत
}

linux.terminal.control.segmentswaitingcount = { $count ->
    [one] { $ws1 }{ $count } भाग अपलोड होण्याच्या प्रतीक्षेत
   *[other] { $ws1 }{ $count } भाग अपलोड होण्याच्या प्रतीक्षेत
}

linux.terminal.control.solstoneappdidnotanswer = solstone ॲपने वेळेत प्रतिसाद दिला नाही; थोड्या वेळाने पुन्हा प्रयत्न करा

linux.terminal.control.solstoneappdidnotanswer2 = solstone ॲपने प्रतिसाद दिला नाही, त्यामुळे काहीही बदललेले नाही; थोड्या वेळाने पुन्हा प्रयत्न करा.

linux.terminal.control.solstoneappisstartingtry = solstone ॲप सुरू होत आहे; थोड्या वेळाने पुन्हा प्रयत्न करा.

linux.terminal.control.solstoneappisstillmoving = solstone ॲप अजूनही solstone for { $literal1 } आत हलवत आहे; ते स्वतःच पूर्ण होईल.

linux.terminal.control.solstoneappneedsrestartingbefore = solstone for { $literal1 } आत हलवण्याआधी solstone ॲप रीस्टार्ट करणे आवश्यक आहे.

linux.terminal.control.solstonetmuxhasalreadymoved = solstone for { $literal1 } आधीच आत हलवले गेले आहे.

linux.terminal.control.solstonetmuxhasmoved = solstone for { $literal1 } आत हलवले गेले आहे.

linux.terminal.control.solstonetmuxhasmovedsolstone = solstone for { $literal1 } आत हलवले गेले आहे. solstone ॲप सुरू झाल्यावर उर्वरित काम पूर्ण करते.

linux.terminal.control.solstonetmuxisstillinstalled = solstone for { $literal1 } या कॉम्प्युटरवर अजूनही इंस्टॉल आहे, त्यामुळे टर्मिनल आत्ता बंद राहते

linux.terminal.control.stopold = जुने ॲप थांबवत आहे

linux.terminal.control.thismovessolstonetmuxinto = हे solstone for { $literal1 } ला या ॲपमध्ये हलवते आणि ते कायमचे थांबते. त्याकडे प्रतीक्षेत असलेले सर्व या ॲपमधून तुमच्या जर्नलमध्ये जाते आणि जे जाऊ शकत नाही ते या कॉम्प्युटरवरच राहते. हे ॲप अजून पेअर केलेले नसल्यास, ते solstone for { $literal1 } वापरत असलेल्या जर्नलशी पेअर होते. ते आत्ता हलवायचे का? [y/N]

linux.terminal.control.tmux = { $ws1 }{ $literal2 }: { $value1 }

linux.terminal.control.tmuxsegmentscount = { $count ->
    [one] { $ws1 }solstone for { $literal2 } मधील { $count } भाग अपलोड होण्याच्या प्रतीक्षेत
   *[other] { $ws1 }solstone for { $literal2 } मधील { $count } भाग अपलोड होण्याच्या प्रतीक्षेत
}

linux.terminal.control.waitinganswer = { $ws1 }प्रतीक्षेत: { $answer }

linux.terminal.malformedcommand = चुकीच्या स्वरूपातील कमांड

linux.terminal.reason.differentjournal = जुन्या ॲपने दुसरे जर्नल वापरले होते

linux.terminal.reason.forbidden = जर्नलने याची अनुमती दिली नाही

linux.terminal.reason.httpstatus = जर्नलकडून त्रुटी आली

linux.terminal.reason.httpstatuscode = जर्नलने त्रुटी { $code } परत पाठवली

linux.terminal.reason.journaltooold = जर्नलची आवृत्ती खूप जुनी आहे

linux.terminal.reason.journalunreachable = जर्नलशी संपर्क होत नाही

linux.terminal.reason.nooldpairing = जुने पेअरिंग सापडले नाही

linux.terminal.reason.operationconflict = दोन विनंत्यांमध्ये टक्कर झाली

linux.terminal.reason.other = पुन्हा प्रयत्न केला जाईल

linux.terminal.reason.paireddevicenotfound = जुने पेअरिंग सापडले नाही

linux.terminal.reason.protocolunsupported = जर्नलला अपडेट आवश्यक आहे

linux.terminal.reason.replayforbidden = ती विनंती आधीच वापरली गेली आहे

linux.terminal.reason.requestinvalid = विनंती स्वीकारली गेली नाही

linux.terminal.reason.selfreplacement = जुन्या ॲपचे पेअरिंग हेच आहे

linux.terminal.reason.targetconflict = जुने पेअरिंग आधीच बदलले आहे

linux.terminal.reason.twooldpairings = एकापेक्षा जास्त जुनी पेअरिंग आढळली

linux.terminal.reason.unknowncode = अज्ञात कारण ({ $code })

linux.terminal.state.stoppedbyerrorrestartingerror = त्रुटीमुळे थांबले, रीस्टार्ट होत आहे: { $error }

linux.terminal.state.stoppedbyitself = इंजिन स्वतःच थांबले

linux.terminal.takeover.couldnotremoveerror = { $value1 } काढून टाकता आले नाही: { $error }

linux.terminal.takeover.isnotsolstonetmuxservice = { $value1 } ही solstone for { $literal1 } सर्व्हिस नाही, त्यामुळे काहीही बदलले नाही.

linux.terminal.takeover.stillrunning = solstone for { $literal1 } अजूनही सुरू आहे.

linux.terminal.takeover.stillstopping = solstone for { $literal1 } अजूनही थांबत आहे.

linux.terminal.takeover.wouldnotstop = solstone for { $literal1 } थांबले नाही.

linux.terminal.takeoverrunner.couldnotsaveterminalsettings = टर्मिनल सेटिंग्ज सेव्ह करता आल्या नाहीत: { $error }

linux.terminal.takeoverrunner.couldnotturnterminalerror = टर्मिनल चालू करता आले नाही: { $error }

linux.terminal.warning = चेतावणी: { $detail }

linux.tile.manage = "टाइल" मध्ये व्यवस्थापित करा

linux.tile.moreoptions = अधिक पर्याय

linux.tile.notice.busy = तुमच्या जर्नलवर खूप जास्त टाइल उघड्या आहेत. तुम्ही वापरत नसलेली एक टाइल बंद करा किंवा नंतर पुन्हा प्रयत्न करा.

linux.tile.notice.cantopenhere = या कॉम्प्युटरवर टाइल उघडू शकत नाहीत.

linux.tile.notice.closed = ही टाइल बंद झाली. ती अजूनही तेथे असल्यास होमवरून पुन्हा उघडा.

linux.tile.notice.offline = आत्ता तुमच्या जर्नलशी संपर्क होत नाही. ही टाइल उघडण्यासाठी पुन्हा कनेक्ट करा.

linux.tile.reload = पुन्हा लोड करा

linux.tile.reloadtile = टाइल पुन्हा लोड करा

linux.tile.unpin = होमवरून काढून टाका

linux.ui.terminalterminalstatus = टर्मिनल: { $terminal-status }

linux.welcome.alert = तुमच्या जर्नलकडून अलर्ट मिळवण्यासाठी ते कनेक्ट करा.

linux.welcome.another = दुसरा कॉम्प्युटर वापरा

linux.welcome.back = ‹ मागे

linux.welcome.begin = चला आठवणी ठेवायला सुरुवात करूया

linux.welcome.confirm = तुम्ही पुष्टी केल्यावर तुमच्या प्रतीक्षेत असलेल्या आठवणी या जर्नलमध्ये जातील.

linux.welcome.connect = तुमचे जर्नल कनेक्ट करा

linux.welcome.connectsubmit = कनेक्ट करा

linux.welcome.create = तुमचे जर्नल तयार करा

linux.welcome.demodevices = डिव्हाइस

linux.welcome.demonetwork = नेटवर्क

linux.welcome.demopair = डिव्हाइस पेअर करा

linux.welcome.existing = माझ्याकडे आधीच जर्नल आहे

linux.welcome.find = ज्या कॉम्प्युटरवर तुमचे जर्नल सुरू आहे त्यावर किंवा आधीच पेअर केलेल्या कोणत्याही डिव्हाइसवर तुमच्या जर्नलचा डॅशबोर्ड उघडा. फोनवर, आधी "अधिक" निवडा. नेटवर्क व्ह्यूमध्ये डिव्हाइसपर्यंत स्क्रोल करा आणि "डिव्हाइस पेअर करा" निवडा.

linux.welcome.here = या डिव्हाइसवर

linux.welcome.intro = तुम्ही आत्ता सुरू करू शकता. तुम्ही तुमचे जर्नल कनेक्ट करेपर्यंत तुमच्या आठवणी या डिव्हाइसवर प्रतीक्षेत राहतात.

linux.welcome.legendbook = तुमच्या जर्नलमध्ये

linux.welcome.legenddevice = या डिव्हाइसवर

linux.welcome.legendplay = ॲनिमेशन पुन्हा प्ले करा

linux.welcome.linux = linux

linux.welcome.local = तुम्ही तुमचे जर्नल कनेक्ट करेपर्यंत तुमच्या आठवणी या डिव्हाइसवर प्रतीक्षेत राहतात.

linux.welcome.mac = mac

linux.welcome.range = आधी तुमचे जर्नल कनेक्ट करा, म्हणजे किती मागच्या दिवसांपर्यंत जायचे ते फक्त एकदाच निवडावे लागेल.

linux.welcome.save = या डिव्हाइसवर तुमची निवड सेव्ह करता आली नाही. पुन्हा प्रयत्न करा.

linux.welcome.saveretrying = या डिव्हाइसवर तुमची निवड अजून सेव्ह करता आली नाही. solstone ॲप सुरू असताना तुमची निवड लागू राहते आणि ॲप ती सेव्ह करण्याचा प्रयत्न करत राहते.

linux.welcome.service = पेअरिंग लिंक वापरण्यासाठी होमवरून solstone ॲप सुरू करा.

linux.welcome.some = काही आठवणी या डिव्हाइसवर प्रतीक्षेत आहेत.

linux.welcome.startingdetail = तुम्हाला पेअरिंग लिंक पेस्ट करता यावी म्हणून solstone ॲप सुरू करत आहे.

linux.welcome.title = solstone मध्ये तुमचे स्वागत आहे.

linux.welcome.unknown = हे डिव्हाइस अजून पूर्ण संख्या दाखवू शकत नाही.

linux.welcome.waiting = { $count ->
    [one] { $formatted } आठवण प्रतीक्षेत
   *[other] { $formatted } आठवणी प्रतीक्षेत
}

linux.welcome.where = कुठे ते दाखवा

linux.welcome.windows = windows

linux.window.addmore = आणखी जोडा

linux.window.allcaughtup = सर्व अद्ययावत आहे

linux.window.audioactivityonly = "स्क्रीन" विभागात "फक्त ॲक्टिव्हिटी" बंद करा, सेटिंग्ज सेव्ह करा, मग ॲप रीस्टार्ट करा.

linux.window.audiobreath = स्क्रीन बंद असतानाही solstone ॲप तुमच्या जर्नलसाठी आवाज घेते.

linux.window.audioinputs = मायक्रोफोन आणि कॉम्प्युटरचा आवाज

linux.window.audiounavailable = तुमच्या आवाजाच्या सेटिंग्ज तपासा, मग ऑडिओ बंद करून पुन्हा चालू करा.

linux.window.available = उपलब्ध

linux.window.brightharbor = उजळ · बंदर

linux.window.browserdiscard = प्रतीक्षेतील ब्राउझर पेज टाकून द्या

linux.window.browserdiscardcommit = पेज टाकून द्या

linux.window.browserdiscardconfirm = तुमच्या जर्नलमध्ये जाण्याच्या प्रतीक्षेत असलेली ब्राउझर पेज या कॉम्प्युटरवरून हटवली जातील.

linux.window.browserdiscarded = टाकून दिले

linux.window.browserdiscardfailed = टाकून देणे पूर्ण करता आले नाही. उरलेली पेज अजूनही या कॉम्प्युटरवर आहेत.

linux.window.browserroomfull = या कॉम्प्युटरवरील ब्राउझर पेजची जागा भरली आहे. प्रतीक्षेतील पेज तुमच्या जर्नलमध्ये जाईपर्यंत किंवा तुम्ही ती टाकून देईपर्यंत नवीन पेज येत नाहीत.

linux.window.browsers = ब्राउझर

linux.window.browsersbreath = तुम्ही अनुमती दिलेल्या साइटवर solstone एक्सटेंशन पेजचा मजकूर आणि त्याची ढोबळ मांडणी घेते आणि ते सर्व तुमच्या जर्नलमध्ये जाते.

linux.window.browsersgap = पेज solstone एक्सटेंशनमधून येतात. यासाठी येथे कोणताही स्विच नाही.

linux.window.cancel = रद्द करा

linux.window.checkingyourjournal = तुमचे जर्नल तपासत आहे.

linux.window.choosefiles = फाइल निवडा…

linux.window.choosenewdownloadname = आधीची फाइल ठेवण्यासाठी नवीन नाव निवडा

linux.window.close = बंद करा

linux.window.connectajournal = जर्नल कनेक्ट करा

linux.window.connected = कनेक्ट झाले

linux.window.connection = कनेक्शन

linux.window.everythinginyourjournal = सर्व काही तुमच्या जर्नलमध्ये आहे

linux.window.exitfullscreen = पूर्ण स्क्रीनमधून बाहेर पडा

linux.window.files = फाइल

linux.window.foregroundtitleurlidle = { $route }; समोर { $foreground }; शीर्षक { $title }; URL { $url }; वापरात नाही { $idle }

linux.window.goesalongwithit = यासोबतच येते

linux.window.help = मदत

linux.window.home = ‹ होम

linux.window.home.vcb176487 = होम

linux.window.import = इंपोर्ट

linux.window.keptonthiscomputer = या कॉम्प्युटरवर ठेवलेले

linux.window.keptpartial = { $size } (अपूर्ण)

linux.window.kilobytes = { $size } KB

linux.window.lastreached = शेवटचा संपर्क

linux.window.lasttakenin = शेवटचे घेतले

linux.window.leftout = वगळले

linux.window.megabytes = { $size } MB

linux.window.nothingyet = अजून काही नाही

linux.window.notpaired = पेअर केलेले नाही

linux.window.obsidian = { $literal1 }

linux.window.offsub = कधीही चालू करा.

linux.window.ok = ठीक

linux.window.onthisdevice = या डिव्हाइसवर

linux.window.pause = पॉज करा ▾

linux.window.recent = अलीकडचे

linux.window.remove = काढून टाका

linux.window.remove.vf022f0fa = { $value1 } काढून टाकायचे का?

linux.window.resume = पुन्हा सुरू करा

linux.window.screen = स्क्रीन

linux.window.screenactivityfailed = या कॉम्प्युटरवर डेस्कटॉपवरील ॲक्टिव्हिटी सेव्ह करता आली नाही. मोकळी जागा तपासा, मग "पुन्हा प्रयत्न करा" निवडा.

linux.window.screenaudioandactivitystillon = ऑडिओ आणि ॲक्टिव्हिटी अजून चालू आहेत.

linux.window.screenaudiostillon = ऑडिओ अजून चालू आहे.

linux.window.screenbreath = तुमच्या जर्नलसाठी तुमच्या स्क्रीनवर जे आहे ते solstone ॲप घेते. तुम्ही खाली बंद न केल्यास स्क्रीनसोबत डेस्कटॉपवरील ॲक्टिव्हिटी सुरू होते.

linux.window.screenloginunavailable = समोर कोणते सेशन आहे ते तपासता येत नाही.

linux.window.screenloginunavailabledetail = समोर कोणते सेशन आहे ते तपासता येत नाही. { $literal1 } सुरू आहे याची खात्री करा, मग "पुन्हा प्रयत्न करा" निवडा.

linux.window.screenmissingelements = स्क्रीन घेणे सुरू होऊ शकत नाही: { $literal1 } मध्ये { $elements } नाही. तुमच्या पॅकेज मॅनेजरने { $literal1 } { $literal2 }, good आणि base प्लगइन इंस्टॉल करा, मग "पुन्हा प्रयत्न करा" निवडा.

linux.window.screenmissingelementsx11 = स्क्रीन घेणे सुरू होऊ शकत नाही: { $literal1 } मध्ये { $elements } नाही. तुमच्या पॅकेज मॅनेजरने { $literal1 } good आणि base प्लगइन इंस्टॉल करा, मग "पुन्हा प्रयत्न करा" निवडा.

linux.window.screenretrying = पहिल्या प्रयत्नात स्क्रीन घेणे सुरू झाले नाही. थोड्या वेळाने पुन्हा प्रयत्न करत आहे.

linux.window.screensharingnotallowed = स्क्रीन शेअरिंगला अनुमती दिली नव्हती. तुमची स्क्रीन शेअर करण्यासाठी "पुन्हा प्रयत्न करा" निवडा किंवा डेस्कटॉपवरील ॲक्टिव्हिटी थांबवण्यासाठी स्क्रीन बंद करा.

linux.window.screensound = आवाजामध्ये तुमच्या मायक्रोफोनचा आवाज आणि हा कॉम्प्युटर वाजवतो तो आवाज येतो. त्यांपैकी एक उपलब्ध नसेल तरी दुसरा येत राहतो.

linux.window.screenstartfailed = स्क्रीन घेणे सुरू करता आले नाही.

linux.window.screenunreachable = तुमच्या डेस्कटॉपशी संपर्क होत नाही.

linux.window.screenunreachabledetail = तुमच्या डेस्कटॉप सेशनशी संपर्क होत नाही. "पुन्हा प्रयत्न करा" निवडा किंवा लॉग आउट करून पुन्हा लॉग इन करा.

linux.window.screenwaiting = स्क्रीन घेण्याच्या प्रतीक्षेत.

linux.window.sidebar = साइडबार

linux.window.sofar = आत्तापर्यंत

linux.window.somethingyouwereaddingdidntfinish = तुम्ही जोडत असलेली कोणतीतरी गोष्ट पूर्णपणे सेव्ह झाली नाही. ती पुन्हा जोडा.

linux.window.sources = स्रोत

linux.window.startatlogin = लॉग इन केल्यावर सुरू करा

linux.window.startsatlogin = तुम्ही या कॉम्प्युटरवर लॉग इन केल्यावर solstone ॲप सुरू होते.

linux.window.status = स्थिती

linux.window.status.vaff1290e = ‹ स्थिती

linux.window.takeoutphotos.action.addmissingparts = राहिलेले भाग जोडा…

linux.window.takeoutphotos.action.addmoreparts = आणखी भाग जोडा…

linux.window.takeoutphotos.action.cancel = रद्द करा

linux.window.takeoutphotos.action.cancelimport = इंपोर्ट रद्द करा

linux.window.takeoutphotos.action.cancelscan = स्कॅन रद्द करा

linux.window.takeoutphotos.action.chooseanotherfolder = दुसरे फोल्डर निवडा…

linux.window.takeoutphotos.action.choosearchives = आर्काइव्हचे भाग निवडा…

linux.window.takeoutphotos.action.chooseexporttoresume = पुन्हा सुरू करण्यासाठी एक्सपोर्ट निवडा…

linux.window.takeoutphotos.action.choosefolder = अनपॅक केलेले फोल्डर निवडा…

linux.window.takeoutphotos.action.close = बंद करा

linux.window.takeoutphotos.action.dismiss = डिसमिस करा

linux.window.takeoutphotos.action.done = पूर्ण झाले

linux.window.takeoutphotos.action.locateexport = एक्सपोर्ट शोधा…

linux.window.takeoutphotos.action.openreview = तुमच्या जर्नलमध्ये तपासा

linux.window.takeoutphotos.action.openupdates = अपडेट उघडा

linux.window.takeoutphotos.action.remove = काढून टाका

linux.window.takeoutphotos.action.removea11y = निवडीमधून { $name } काढून टाका

linux.window.takeoutphotos.action.rescantoresume = पुन्हा सुरू करण्यासाठी पुन्हा स्कॅन करा

linux.window.takeoutphotos.action.scanagain = पुन्हा स्कॅन करा

linux.window.takeoutphotos.action.scanexport = एक्सपोर्ट स्कॅन करा

linux.window.takeoutphotos.action.startfreshscan = नवीन स्कॅन सुरू करा

linux.window.takeoutphotos.action.stophere = येथेच थांबवा

linux.window.takeoutphotos.action.tryagain = पुन्हा प्रयत्न करा

linux.window.takeoutphotos.action.viewinjournal = तुमच्या जर्नलमध्ये पहा

linux.window.takeoutphotos.availability.featuredisabled = Google Takeout फोटो स्कॅनिंग या बिल्डमध्ये अजून तयार नाही. तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

linux.window.takeoutphotos.availability.markunconfirmed = Google Takeout एक्सपोर्ट स्कॅन करण्याआधी तुमच्या जर्नलच्या खुणेची पुष्टी करा. तुम्ही पुष्टी करेपर्यंत काहीही तुमच्या जर्नलमध्ये जात नाही.

linux.window.takeoutphotos.availability.offline = आत्ता तुमच्या जर्नलशी संपर्क होत नाही. कोणते संस्मरणीय फोटो जर्नलमध्ये आणायचे हे निवडण्यासाठी solstone ॲपला तुमच्या जर्नलची गरज आहे. कनेक्ट झाल्यावर पुन्हा प्रयत्न करा.

linux.window.takeoutphotos.availability.serviceunavailable = Google Takeout फोटो स्कॅनिंग आत्ता उपलब्ध नाही. तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

linux.window.takeoutphotos.availability.unpaired = Google Takeout मधील फोटो इंपोर्ट करण्यासाठी जर्नल कनेक्ट करा. कोणते संस्मरणीय फोटो जर्नलमध्ये आणायचे हे तुमचे जर्नल निवडते.

linux.window.takeoutphotos.cancelconfirm.heading = फोटो आणणे थांबवायचे का?

linux.window.takeoutphotos.cancelconfirm.keepgoing = पुढे सुरू ठेवा

linux.window.takeoutphotos.cancelconfirm.matched = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमधील फोटोशी आधीच जुळला आहे आणि लिंक केलेला राहतो.
   *[other] { $display } फोटो तुमच्या जर्नलमधील फोटोंशी आधीच जुळले आहेत आणि लिंक केलेले राहतात.
}

linux.window.takeoutphotos.cancelconfirm.received = { $count ->
    [one] 1 फोटो आधीच तुमच्या जर्नलमध्ये आला आहे आणि तिथेच राहतो; तुम्ही तुमच्या जर्नलमध्ये हा इंपोर्ट तपासू शकता किंवा एकेक फोटो हटवू शकता.
   *[other] { $display } फोटो आधीच तुमच्या जर्नलमध्ये आले आहेत आणि तिथेच राहतात; तुम्ही तुमच्या जर्नलमध्ये हा इंपोर्ट तपासू शकता किंवा एकेक फोटो हटवू शकता.
}

linux.window.takeoutphotos.cancelconfirm.remaining = { $count ->
    [one] उरलेला 1 फोटो आणला जाणार नाही.
   *[other] उरलेले { $display } फोटो आणले जाणार नाहीत.
}

linux.window.takeoutphotos.cancelconfirm.stop = फोटो आणणे थांबवा

linux.window.takeoutphotos.cancelconfirm.untouched = तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.

linux.window.takeoutphotos.cancelled.bodynone = तुमच्या जर्नलमध्ये काहीही जोडले गेले नाही. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.cancelled.heading = इंपोर्ट रद्द झाला

linux.window.takeoutphotos.cancelled.nomore = आणखी फोटो येणार नाहीत. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.cancelled.received = { $count ->
    [one] आधीच आलेला 1 फोटो तुमच्या जर्नलमध्ये राहतो.
   *[other] आधीच आलेले { $display } फोटो तुमच्या जर्नलमध्ये राहतात.
}

linux.window.takeoutphotos.cancelled.stoppedheading = इंपोर्ट थांबला

linux.window.takeoutphotos.completed.availability = { $count ->
    [one] तुमच्या जर्नलने तो फोटो ठेवल्यास, जर्नलने त्याचे वर्णन केल्यावर तो त्याच्या दिवशी दिसेल.
   *[other] तुमचे जर्नल जे फोटो ठेवते ते, जर्नलने त्यांचे वर्णन केल्यावर त्यांच्या दिवशी दिसतील.
}

linux.window.takeoutphotos.completed.localdups = { $count ->
    [one] या एक्सपोर्टमधील 1 डुप्लिकेट कॉपी या कॉम्प्युटरवरच एकत्र केली.
   *[other] या एक्सपोर्टमधील { $display } डुप्लिकेट कॉपी या कॉम्प्युटरवरच एकत्र केल्या.
}

linux.window.takeoutphotos.completed.maincopyplain = तुमचा एक्सपोर्ट तुमची मुख्य कॉपी म्हणून आहे तिथेच राहतो.

linux.window.takeoutphotos.completed.maincopyreceived = तुमचा एक्सपोर्ट तुमची मुख्य कॉपी म्हणून आहे तिथेच राहतो. तुम्ही तुमच्या जर्नलमध्ये हा इंपोर्ट तपासू शकता किंवा एकेक फोटो हटवू शकता.

linux.window.takeoutphotos.completed.matched.allbody = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि दुसरी कॉपी न जोडता लिंक केला गेला.
   *[other] निवडलेले सर्व { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि दुसरी कॉपी न जोडता लिंक केले गेले.
}

linux.window.takeoutphotos.completed.matched.heading = Google Takeout मधील फोटो जुळले

linux.window.takeoutphotos.completed.matched.partialbody = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि दुसरी कॉपी न जोडता लिंक केला गेला.
   *[other] निवडलेले { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि दुसरी कॉपी न जोडता लिंक केले गेले.
}

linux.window.takeoutphotos.completed.otherleftout = { $count ->
    [one] निवडलेला इतर 1 फोटो तुमच्या जर्नलमध्ये आधी वगळला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले इतर { $display } फोटो तुमच्या जर्नलमध्ये आधी वगळले होते आणि ते बाहेरच राहिले.
}

linux.window.takeoutphotos.completed.othermatched = { $count ->
    [one] निवडलेला इतर 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि दुसरी कॉपी न जोडता लिंक केला गेला.
   *[other] निवडलेले इतर { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि दुसरी कॉपी न जोडता लिंक केले गेले.
}

linux.window.takeoutphotos.completed.othersuppressed = { $count ->
    [one] निवडलेला इतर 1 फोटो तुमच्या जर्नलमधून आधी काढून टाकला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले इतर { $display } फोटो तुमच्या जर्नलमधून आधी काढून टाकले होते आणि ते बाहेरच राहिले.
}

linux.window.takeoutphotos.completed.received.heading = Google Takeout मधील फोटो मिळाले

linux.window.takeoutphotos.completed.received.plain = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये पोहोचला.
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये पोहोचले.
}

linux.window.takeoutphotos.completed.received.single = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आला ({ $date }).
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आले ({ $date }).
}

linux.window.takeoutphotos.completed.received.span = { $display } फोटो तुमच्या जर्नलमध्ये आले ({ $earliest } ते { $latest }).

linux.window.takeoutphotos.completed.stayedout.allleftout = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधी वगळला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले सर्व { $display } फोटो तुमच्या जर्नलमध्ये आधी वगळले होते आणि ते बाहेरच राहिले.
}

linux.window.takeoutphotos.completed.stayedout.allsuppressed = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमधून आधी काढून टाकला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले सर्व { $display } फोटो तुमच्या जर्नलमधून आधी काढून टाकले होते आणि ते बाहेरच राहिले.
}

linux.window.takeoutphotos.completed.stayedout.heading = कोणतेही नवीन फोटो जोडले नाहीत

linux.window.takeoutphotos.destination = ठिकाण

linux.window.takeoutphotos.details.leftoutreceipt = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आधी वगळला होता (बाहेरच राहिला)
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आधी वगळले होते (बाहेरच राहिले)
}

linux.window.takeoutphotos.details.linked = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्याशी जुळला (लिंक केला)
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्यांशी जुळले (लिंक केले)
}

linux.window.takeoutphotos.details.localdups = { $count ->
    [one] एक्सपोर्टमध्ये 1 डुप्लिकेट कॉपी एकत्र केली
   *[other] एक्सपोर्टमध्ये { $display } डुप्लिकेट कॉपी एकत्र केल्या
}

linux.window.takeoutphotos.details.otherleftout = { $count ->
    [one] इतर 1 आयटम वगळला
   *[other] इतर { $display } आयटम वगळले
}

linux.window.takeoutphotos.details.summary = इंपोर्ट तपशील

linux.window.takeoutphotos.details.suppressed = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमधून आधी काढून टाकला होता (बाहेरच राहिला)
   *[other] { $display } फोटो तुमच्या जर्नलमधून आधी काढून टाकले होते (बाहेरच राहिले)
}

linux.window.takeoutphotos.details.unreadable = { $count ->
    [one] न वाचता येणारा 1 आयटम वगळला
   *[other] न वाचता येणारे { $display } आयटम वगळले
}

linux.window.takeoutphotos.details.unsupported = { $count ->
    [one] सपोर्ट नसलेल्या फॉरमॅटमधील 1 फोटो वगळला
   *[other] सपोर्ट नसलेल्या फॉरमॅटमधील { $display } फोटो वगळले
}

linux.window.takeoutphotos.discovery.a11y.scanphotos = { $name } मधील फोटो तपासा आणि स्कॅन करा

linux.window.takeoutphotos.discovery.action.scanphotos = फोटो स्कॅन करा…

linux.window.takeoutphotos.discovery.guarantee = आहे तिथेच स्कॅन करते. संपूर्ण आर्काइव्ह कॉपी होत नाही, फक्त संस्मरणीय फोटो जर्नलमध्ये येतात आणि तुमचा एक्सपोर्ट मुख्य कॉपी म्हणून राहतो.

linux.window.takeoutphotos.discovery.kindphotos = संभाव्य Google Photos एक्सपोर्ट

linux.window.takeoutphotos.discovery.kindphotosmixedexport = संभाव्य Google Photos एक्सपोर्ट · मिश्र एक्सपोर्ट

linux.window.takeoutphotos.discovery.kindphotosmixedzip = संभाव्य Google Photos एक्सपोर्ट · मिश्र ZIP

linux.window.takeoutphotos.discovery.mixedcaveat = या एक्सपोर्टमधील इतर Google Takeout उत्पादने येथे इंपोर्ट होत नाहीत. दुसरे सपोर्ट असलेले Google Takeout उत्पादन आणण्यासाठी Google Photos शिवाय वेगळा एक्सपोर्ट मागवा.

linux.window.takeoutphotos.discovery.reasonphotos = ZIP सूची Google Photos शी जुळते.

linux.window.takeoutphotos.discovery.reasonphotosgroup = { $count ->
    [one] 1 भागातील ZIP सूची Google Photos शी जुळते.
   *[other] { $display } भागांमधील ZIP सूची Google Photos शी जुळतात.
}

linux.window.takeoutphotos.empty.noeligible.body = solstone ॲपला या एक्सपोर्टमध्ये तपासण्यायोग्य कोणतेही JPEG किंवा PNG फोटो आढळले नाहीत. तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.

linux.window.takeoutphotos.empty.noeligible.heading = तपासण्यासाठी योग्य फोटो नाहीत

linux.window.takeoutphotos.empty.nomemorable.body = { $count ->
    [one] तपासलेल्या 1 फोटोमधून कोणताही संस्मरणीय फोटो मिळाला नाही. तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.
   *[other] तपासलेल्या { $display } फोटोंमधून कोणताही संस्मरणीय फोटो मिळाला नाही. तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.
}

linux.window.takeoutphotos.empty.nomemorable.heading = आणण्यासाठी कोणतेही संस्मरणीय फोटो नाहीत

linux.window.takeoutphotos.empty.nophotos.body = solstone ॲपला या एक्सपोर्टमध्ये तपासण्यासाठी कोणत्याही फोटो फाइल आढळल्या नाहीत. तुमचा एक्सपोर्ट जसा आहे तसाच राहतो.

linux.window.takeoutphotos.empty.nophotos.heading = तपासण्यासाठी कोणतेही फोटो आढळले नाहीत

linux.window.takeoutphotos.failed.archive.body = आर्काइव्हचे एक किंवा अधिक भाग खराब किंवा अपूर्ण दिसतात. संबंधित भाग पुन्हा डाउनलोड करा किंवा Google Takeout कडून नवीन एक्सपोर्ट मागवा, मग पुन्हा प्रयत्न करा. काहीही कॉपी केलेले नाही.

linux.window.takeoutphotos.failed.archive.bodypartial = आर्काइव्हचे एक किंवा अधिक भाग खराब किंवा अपूर्ण दिसतात. संबंधित भाग पुन्हा डाउनलोड करा किंवा Google Takeout कडून नवीन एक्सपोर्ट मागवा, मग उरलेले फोटो आणण्यासाठी पुन्हा स्कॅन करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.failed.archive.heading = हा आर्काइव्ह वाचता आला नाही

linux.window.takeoutphotos.failed.encrypted.body = solstone ॲप पासवर्डने संरक्षित केलेला आर्काइव्ह स्कॅन करू शकत नाही. आधी तो अनपॅक करा आणि त्याऐवजी फोल्डर निवडा. काहीही कॉपी केलेले नाही.

linux.window.takeoutphotos.failed.encrypted.heading = एन्क्रिप्टेड आर्काइव्ह वाचता आला नाही

linux.window.takeoutphotos.failed.folder.body = solstone ॲपला हे फोल्डर वाचणे पूर्ण करता आले नाही. त्यात वाचता येणाऱ्या लोकल फाइल आहेत आणि शॉर्टकट, alias किंवा फक्त क्लाउडवर असलेल्या फाइल नाहीत याची खात्री करा, मग पुन्हा प्रयत्न करा. काहीही कॉपी केलेले नाही.

linux.window.takeoutphotos.failed.folder.bodypartial = solstone ॲपला हे फोल्डर वाचणे पूर्ण करता आले नाही. त्यात वाचता येणाऱ्या लोकल फाइल आहेत आणि शॉर्टकट, alias किंवा फक्त क्लाउडवर असलेल्या फाइल नाहीत याची खात्री करा, मग उरलेले फोटो आणण्यासाठी पुन्हा स्कॅन करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.failed.folder.heading = हे एक्सपोर्ट फोल्डर वाचता आले नाही

linux.window.takeoutphotos.failed.generic.body = इंपोर्ट पूर्ण होण्याआधी काहीतरी चुकले. तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

linux.window.takeoutphotos.failed.generic.bodymsg = { $errorMessage } तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

linux.window.takeoutphotos.failed.generic.bodypartial = इंपोर्ट पूर्ण होण्याआधी काहीतरी चुकले. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.failed.generic.bodypartialmsg = { $errorMessage } तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.failed.generic.heading = Google Takeout मधील फोटोंचा इंपोर्ट पूर्ण करता आला नाही

linux.window.takeoutphotos.failed.limit.body = आहे तिथेच केलेल्या एका इंपोर्टमध्ये मावेल त्यापेक्षा जास्त फाइल किंवा डेटा या एक्सपोर्टमध्ये आहे. क्रमांक दिलेले भाग वगळण्याऐवजी Google Takeout कडून लहान पण पूर्ण एक्सपोर्ट मागवा. काहीही कॉपी केलेले नाही.

linux.window.takeoutphotos.failed.limit.bodypartial = या एक्सपोर्टने आहे तिथेच केलेल्या एका इंपोर्टची मर्यादा ओलांडली आहे. क्रमांक दिलेले भाग वगळण्याऐवजी Google Takeout कडून लहान पण पूर्ण एक्सपोर्ट मागवा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.failed.limit.heading = एकाच वेळी इंपोर्ट करण्यासाठी एक्सपोर्ट खूप मोठा आहे

linux.window.takeoutphotos.failed.limittgz.body = या TGZ एक्सपोर्टने TGZ इंपोर्टची मर्यादा ओलांडली आहे. आधी तो अनपॅक करा आणि फोल्डर निवडा, किंवा Google Takeout कडून ZIP किंवा लहान पण पूर्ण एक्सपोर्ट मागवा. काहीही कॉपी केलेले नाही.

linux.window.takeoutphotos.failed.limittgz.bodypartial = या TGZ एक्सपोर्टने TGZ इंपोर्टची मर्यादा ओलांडली आहे. उरलेले फोटो आणण्यासाठी आधी तो अनपॅक करा आणि फोल्डर निवडा, किंवा Google Takeout कडून ZIP किंवा लहान पण पूर्ण एक्सपोर्ट मागवा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.failed.limittgz.heading = TGZ इंपोर्टसाठी एक्सपोर्ट खूप मोठा आहे

linux.window.takeoutphotos.failed.space.body = तुमचे जर्नल जिथे आहे तिथे जागा मोकळी करा, मग पुन्हा सुरुवात करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.failed.space.bodypartial = तुमचे जर्नल जिथे आहे तिथे जागा मोकळी करा, मग उरलेले फोटो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.failed.space.heading = तुमच्या जर्नलसाठी पुरेशी जागा नाही

linux.window.takeoutphotos.heading = Google Takeout मधील फोटो

linux.window.takeoutphotos.how.b1 = solstone ॲप तुमच्या ZIP किंवा TGZ भागांमधून किंवा अनपॅक केलेल्या एक्सपोर्ट फोल्डरमधून फोटोंच्या तारखा, स्थाने, आवडते फोटो आणि आयटम स्क्रीनशॉट आहे, शेअर केलेला आहे की ट्रॅशमध्ये आहे ते या कॉम्प्युटरवरच वाचते.

linux.window.takeoutphotos.how.b2 = फक्त या तपशिलावरूनच तुमच्या दिवसांचे कोणते संस्मरणीय फोटो आहेत हे तुमचे जर्नल ठरवते; फाइलचे पाथ, फाइलची नावे, अल्बमची नावे आणि लोकांच्या सूची या कॉम्प्युटरवरच राहतात.

linux.window.takeoutphotos.how.b3 = तुम्ही पुष्टी करेपर्यंत कोणतीही फोटो इमेज तुमच्या जर्नलमध्ये जात नाही आणि त्यानंतर फक्त निवडलेल्या फोटोंच्या लहान कॉपी येतात.

linux.window.takeoutphotos.how.b4 = तुम्ही आवडते म्हणून खूण न केल्यास शेअर केलेले फोटो बाहेरच राहतात.

linux.window.takeoutphotos.how.b5 = ही आवृत्ती JPEG आणि PNG फोटो वाचते; व्हिडिओ वगळले जातात आणि HEIC सारखे इतर फोटो फॉरमॅट वगळले जातात आणि मोजले जातात.

linux.window.takeoutphotos.how.b6 = तुम्ही पुष्टी केल्यानंतर निवडलेल्या फोटोंसाठी TGZ आर्काइव्ह या कॉम्प्युटरवरच दुसऱ्यांदा वाचावा लागतो.

linux.window.takeoutphotos.how.b7 = फक्त क्लाउडवर असलेल्या फाइल डाउनलोड केल्या जात नाहीत आणि हे कधीही Google मध्ये साइन इन करत नाही, तसेच तुमचा एक्सपोर्ट स्वतःहून तपासत राहत नाही.

linux.window.takeoutphotos.how.trigger = स्कॅनिंग कसे काम करते

linux.window.takeoutphotos.interrupted.changedheading = पॉज केले · एक्सपोर्ट बदलला

linux.window.takeoutphotos.interrupted.changedscanbody = स्कॅन सुरू असताना एक्सपोर्ट बदलल्यामुळे नवीन स्कॅन सुरू करा. तुमच्या जर्नलमध्ये काहीही गेले नाही.

linux.window.takeoutphotos.interrupted.changedtransferbody = स्कॅन केल्यानंतर एक्सपोर्ट बदलल्यामुळे उरलेले फोटो आणण्यासाठी नवीन स्कॅन सुरू करा.

linux.window.takeoutphotos.interrupted.errorbodyinplace = हा इंपोर्ट पूर्ण होण्याआधी मध्येच थांबला. उरलेले फोटो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.

linux.window.takeoutphotos.interrupted.errorbodyinplacemsg = { $errorMessage } उरलेले कोणतेही फोटो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.

linux.window.takeoutphotos.interrupted.errorbodyrechoose = हा इंपोर्ट पूर्ण होण्याआधी मध्येच थांबला. उरलेले फोटो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.

linux.window.takeoutphotos.interrupted.errorbodyrechoosemsg = { $errorMessage } उरलेले कोणतेही फोटो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.

linux.window.takeoutphotos.interrupted.missingbody = पुन्हा स्कॅन करून उरलेले फोटो आणणे पूर्ण करण्यासाठी ड्राइव्ह पुन्हा कनेक्ट करा किंवा न बदललेला एक्सपोर्ट शोधा.

linux.window.takeoutphotos.interrupted.missingheading = पुन्हा सुरू करता आले नाही · एक्सपोर्ट आढळला नाही

linux.window.takeoutphotos.interrupted.offlineautobody = या फेरीची मुदत संपण्याआधी तुमचे जर्नल पुन्हा कनेक्ट झाल्यास आपोआप पुन्हा सुरू होते; नाहीतर पूर्ण करण्यासाठी तुम्ही तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करू शकता.

linux.window.takeoutphotos.interrupted.offlineautoheading = पॉज केले · तुमच्या जर्नलच्या प्रतीक्षेत

linux.window.takeoutphotos.interrupted.offlinemanualheading = पॉज केले · जर्नलशी संपर्क होत नाही

linux.window.takeoutphotos.interrupted.offlinemanualinplacebody = तुमच्या जर्नलशी संपर्क झाला नाही. ते पुन्हा कनेक्ट झाल्यावर उरलेले फोटो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.

linux.window.takeoutphotos.interrupted.offlinemanualrechoosebody = तुमच्या जर्नलशी संपर्क झाला नाही. ते पुन्हा कनेक्ट झाल्यावर उरलेले फोटो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.

linux.window.takeoutphotos.interrupted.restartbodyinplace = { $count ->
    [one] 1 फोटो आणायचा बाकी आहे. तो आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.
   *[other] { $display } फोटो आणायचे बाकी आहेत. उरलेले आणण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा स्कॅन करा आणि पुन्हा पुष्टी करा.
}

linux.window.takeoutphotos.interrupted.restartbodyrechoose = { $count ->
    [one] 1 फोटो आणायचा बाकी आहे. तो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.
   *[other] { $display } फोटो आणायचे बाकी आहेत. उरलेले पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.
}

linux.window.takeoutphotos.interrupted.restartbodyunknown = तुमचा आधीचा इंपोर्ट पूर्ण झाला नाही. उरलेले फोटो पुन्हा स्कॅन करून आणण्याची पुष्टी करण्यासाठी तुमचा न बदललेला एक्सपोर्ट पुन्हा निवडा.

linux.window.takeoutphotos.interrupted.restartheadingcounts = { $count ->
    [one] निवडलेल्या 1 फोटोपैकी { $doneDisplay } वर इंपोर्ट पॉज केला
   *[other] निवडलेल्या { $totalDisplay } फोटोंपैकी { $doneDisplay } वर इंपोर्ट पॉज केला
}

linux.window.takeoutphotos.interrupted.restartheadingplain = इंपोर्ट पॉज केला

linux.window.takeoutphotos.interrupted.scanbody = तुमच्या जर्नलमध्ये काहीही गेले नाही. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.interrupted.scanheading = स्कॅन पूर्ण झाले नाही

linux.window.takeoutphotos.issue.cloud.body = डाउनलोड सुरू होऊ नये म्हणून solstone ॲप फक्त क्लाउडवर असलेल्या फाइल उघडणार नाही. आधी पूर्ण एक्सपोर्ट या कॉम्प्युटरवर डाउनलोड करा, मग तो पुन्हा निवडा.

linux.window.takeoutphotos.issue.cloud.heading = { $count ->
    [one] 1 फाइल या कॉम्प्युटरवर डाउनलोड केलेली नाही
   *[other] { $display } फाइल या कॉम्प्युटरवर डाउनलोड केलेल्या नाहीत
}

linux.window.takeoutphotos.issue.gap.bodyplural = Google Takeout एखादा फोटो एका भागात आणि त्याची तारखेची फाइल दुसऱ्या भागात ठेवू शकते. सर्व भागांमधील फोटो त्यांच्या तारखेच्या फाइलशी जुळण्यासाठी स्कॅन करण्याआधी भाग { $missing } जोडा.

linux.window.takeoutphotos.issue.gap.bodysingular = Google Takeout एखादा फोटो एका भागात आणि त्याची तारखेची फाइल दुसऱ्या भागात ठेवू शकते. सर्व भागांमधील फोटो त्यांच्या तारखेच्या फाइलशी जुळण्यासाठी स्कॅन करण्याआधी भाग { $missing } जोडा.

linux.window.takeoutphotos.issue.gap.headingplural = भाग { $missing } गहाळ आहेत

linux.window.takeoutphotos.issue.gap.headingsingular = भाग { $missing } गहाळ आहे

linux.window.takeoutphotos.issue.location.body = शॉर्टकट, alias किंवा नेटवर्क फोल्डर नव्हे, तर लोकल ड्राइव्हवरील फाइल किंवा फोल्डर निवडा. काहीही कॉपी केलेले नाही.

linux.window.takeoutphotos.issue.location.heading = सपोर्ट नसलेले एक्सपोर्ट ठिकाण

linux.window.takeoutphotos.issue.mixed.body = एकाच Google Takeout एक्सपोर्टचे वेगवेगळे, क्रमांक दिलेले ZIP किंवा TGZ भाग निवडा.

linux.window.takeoutphotos.issue.mixed.heading = हे भाग एकत्र स्कॅन करता येत नाहीत

linux.window.takeoutphotos.issue.notphotos.body = तुम्ही निवडलेल्यामध्ये solstone ॲपला Google Photos एक्सपोर्ट आढळला नाही. तुमच्या फाइल जशा आहेत तशाच राहतात.

linux.window.takeoutphotos.issue.notphotos.bodysuggested = हे Google Photos ऐवजी { $kind } सारखे दिसते. त्याऐवजी "फाइल निवडा…" वापरून ते निवडा.

linux.window.takeoutphotos.issue.notphotos.heading = येथे Google Photos आढळले नाहीत

linux.window.takeoutphotos.issue.pickerlimit.body = तुम्ही एका वेळी जास्तीत जास्त 128 आर्काइव्ह भाग निवडू शकता, त्यामुळे आधी निवडलेल्या भागांसह ही निवड साफ केली. एकच स्कॅन सुरू करण्याआधी "आणखी भाग जोडा…" वापरून सर्व भाग पुन्हा जास्तीत जास्त 128 च्या गटात निवडा. या मर्यादेचा अर्थ नवीन एक्सपोर्टची गरज आहे असा नाही आणि आधीचे इंपोर्ट आणि पॉज केलेला कोणताही इंपोर्ट तसेच राहतात.

linux.window.takeoutphotos.issue.pickerlimit.heading = एकाच वेळी खूप जास्त आर्काइव्ह भाग निवडले

linux.window.takeoutphotos.issue.unreadable.body = solstone ॲप हा लोकल एक्सपोर्ट उघडू शकले नाही. लोकल ड्राइव्हवरील फाइल वाचण्यायोग्य आहेत याची खात्री करा आणि पुन्हा प्रयत्न करा. काहीही कॉपी केलेले नाही.

linux.window.takeoutphotos.issue.unreadable.heading = तुम्ही जे निवडले ते वाचता आले नाही

linux.window.takeoutphotos.picker.helper = एका एक्सपोर्टमधील सर्व ZIP किंवा TGZ भाग निवडा, किंवा अनपॅक केलेले Google Takeout फोल्डर निवडा.

linux.window.takeoutphotos.preparing.archives = { $count ->
    [one] 1 आर्काइव्ह भाग निवडला ({ $size })
   *[other] { $display } आर्काइव्ह भाग निवडले ({ $size })
}

linux.window.takeoutphotos.preparing.folder = अनपॅक केलेले एक्सपोर्ट फोल्डर: { $folder }

linux.window.takeoutphotos.preparing.tgznote = TGZ भाग सुरुवातीपासून शेवटपर्यंत सलग वाचले जातात, त्यामुळे स्कॅन करताना आणि निवडलेले फोटो आणताना प्रत्येक वेळी आर्काइव्ह या कॉम्प्युटरवरच एकदा वाचला जातो.

linux.window.takeoutphotos.preparing.unknowntotal = { $count ->
    [one] भाग { $parts } निवडला आहे. एका एक्सपोर्टमध्ये किती भाग आहेत हे Google Takeout सांगत नाही, त्यामुळे स्कॅन करण्याआधी कोणतेही उरलेले भाग जोडा.
   *[other] भाग { $parts } निवडले आहेत. एका एक्सपोर्टमध्ये किती भाग आहेत हे Google Takeout सांगत नाही, त्यामुळे स्कॅन करण्याआधी कोणतेही उरलेले भाग जोडा.
}

linux.window.takeoutphotos.prescan.disclosure = तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि तुमची मुख्य कॉपी म्हणून राहतो. solstone ॲप संपूर्ण आर्काइव्ह कधीही कॉपी करत नाही आणि फक्त संस्मरणीय फोटो लहान कॉपी म्हणून येतात. मोठा एक्सपोर्ट या कॉम्प्युटरवर वाचायला थोडा वेळ लागू शकतो.

linux.window.takeoutphotos.recap.leftout = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधी वगळला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले { $display } फोटो तुमच्या जर्नलमध्ये आधी वगळले होते आणि ते बाहेरच राहिले.
}

linux.window.takeoutphotos.recap.matched = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि लिंक केलेला राहतो.
   *[other] निवडलेले { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि लिंक केलेले राहतात.
}

linux.window.takeoutphotos.recap.none = अजून कोणतेही नवीन फोटो आलेले नाहीत.

linux.window.takeoutphotos.recap.received = { $count ->
    [one] 1 फोटो आधीच तुमच्या जर्नलमध्ये आला आहे आणि तिथेच राहतो.
   *[other] { $display } फोटो आधीच तुमच्या जर्नलमध्ये आले आहेत आणि तिथेच राहतात.
}

linux.window.takeoutphotos.recap.suppressed = { $count ->
    [one] निवडलेला 1 फोटो तुमच्या जर्नलमधून आधी काढून टाकला होता आणि तो बाहेरच राहिला.
   *[other] निवडलेले { $display } फोटो तुमच्या जर्नलमधून आधी काढून टाकले होते आणि ते बाहेरच राहिले.
}

linux.window.takeoutphotos.review.body = तुमचे स्कॅन पूर्ण झाले. काहीही येण्याआधी निवडलेले फोटो, तारखांची श्रेणी आणि तपशील तुमच्या जर्नलमध्ये तपासा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.review.bodyresuming = तुमच्या न बदललेल्या एक्सपोर्टचे पुन्हा स्कॅन पूर्ण झाले. उरलेले फोटो आणण्यासाठी तुमच्या जर्नलमध्ये पुष्टी करा. तुमचा एक्सपोर्ट आहे तिथेच राहतो.

linux.window.takeoutphotos.review.heading = तुमच्या जर्नलमध्ये तपासण्यासाठी तयार

linux.window.takeoutphotos.review.headingresuming = तुमच्या जर्नलमध्ये पुष्टी करण्यासाठी तयार

linux.window.takeoutphotos.scan.localdetail = या कॉम्प्युटरवरच फोटोंचा तपशील वाचत आहे आणि तारखा जुळवत आहे. अजून कोणतेही फोटो आणलेले नाहीत.

linux.window.takeoutphotos.scan.localheading = तुमचा एक्सपोर्ट आहे तिथेच स्कॅन करत आहे…

linux.window.takeoutphotos.scan.partcounter = { $total } पैकी भाग { $done }

linux.window.takeoutphotos.scan.photoschecked = { $count ->
    [one] 1 फोटो तपासला
   *[other] { $display } फोटो तपासले
}

linux.window.takeoutphotos.scan.photosfound = { $count ->
    [one] 1 फोटो आढळला
   *[other] { $display } फोटो आढळले
}

linux.window.takeoutphotos.scan.selectingdetail = या तपशिलावरून कोणते फोटो तुमच्या दिवसांचे आहेत हे तुमचे जर्नल निवडत आहे. अजून कोणतेही फोटो आणलेले नाहीत.

linux.window.takeoutphotos.scan.selectingheading = तुमच्या जर्नलसोबत संस्मरणीय फोटो निवडत आहे…

linux.window.takeoutphotos.scan.unreadableskipped = { $count ->
    [one] न वाचता येणारा 1 आयटम वगळला
   *[other] न वाचता येणारे { $display } आयटम वगळले
}

linux.window.takeoutphotos.scan.unsupportedskipped = { $count ->
    [one] सपोर्ट नसलेल्या फॉरमॅटमधील 1 फोटो वगळला
   *[other] सपोर्ट नसलेल्या फॉरमॅटमधील { $display } फोटो वगळले
}

linux.window.takeoutphotos.tile.attention = Google Takeout मधील फोटो · कारण पाहण्यासाठी इंपोर्ट उघडा

linux.window.takeoutphotos.tile.paused = Google Takeout मधील फोटो

linux.window.takeoutphotos.tile.review = Google Takeout मधील फोटो तपासा

linux.window.takeoutphotos.tile.scanning = Google Takeout मधील फोटो

linux.window.takeoutphotos.tile.scanningword = स्कॅन होत आहे

linux.window.takeoutphotos.tile.sending = { $count ->
    [one] 1 पैकी { $doneDisplay } Google Takeout फोटो
   *[other] { $totalDisplay } पैकी { $doneDisplay } Google Takeout फोटो
}

linux.window.takeoutphotos.transfer.arrived = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये पोहोचला.
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये पोहोचले.
}

linux.window.takeoutphotos.transfer.availability = तुमचे जर्नल जे फोटो ठेवते ते, जर्नलने त्यांचे वर्णन केल्यावर त्यांच्या दिवशी दिसतील.

linux.window.takeoutphotos.transfer.heading = निवडलेले फोटो आणत आहे…

linux.window.takeoutphotos.transfer.linked = { $count ->
    [one] 1 फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोशी जुळला आणि दुसरी कॉपी न जोडता लिंक केला गेला.
   *[other] { $display } फोटो तुमच्या जर्नलमध्ये आधीच असलेल्या फोटोंशी जुळले आणि दुसरी कॉपी न जोडता लिंक केले गेले.
}

linux.window.takeoutphotos.transfer.progressarrived = { $count ->
    [one] 1 पैकी { $doneDisplay } फोटो तुमच्या जर्नलमध्ये आला
   *[other] { $totalDisplay } पैकी { $doneDisplay } फोटो तुमच्या जर्नलमध्ये आले
}

linux.window.takeoutphotos.transfer.progressfinished = { $count ->
    [one] निवडलेल्या 1 पैकी { $doneDisplay } फोटो पूर्ण झाला
   *[other] निवडलेल्या { $totalDisplay } पैकी { $doneDisplay } फोटो पूर्ण झाले
}

linux.window.takeoutphotos.transfer.tgznote = तुमच्या TGZ आर्काइव्हमधून निवडलेले फोटो या कॉम्प्युटरवरच वाचत आहे.

linux.window.takeoutphotos.transfer.unreadableskipped = { $count ->
    [one] स्कॅन करताना न वाचता येणारा 1 आयटम वगळला गेला.
   *[other] स्कॅन करताना न वाचता येणारे { $display } आयटम वगळले गेले.
}

linux.window.takeoutphotos.transfer.unsupportedskipped = { $count ->
    [one] स्कॅन करताना सपोर्ट नसलेल्या फॉरमॅटमधील 1 फोटो वगळला गेला.
   *[other] स्कॅन करताना सपोर्ट नसलेल्या फॉरमॅटमधील { $display } फोटो वगळले गेले.
}

linux.window.takeoutphotos.unsupported.body = आहे तिथेच केलेल्या Google Takeout स्कॅनमधून फोटो निवडण्यासाठी तुमच्या जर्नलला अपडेट आवश्यक आहे. तुमचा एक्सपोर्ट आहे तिथेच राहतो आणि कॉपी केला जात नाही.

linux.window.takeoutphotos.unsupported.heading = Google Takeout मधील फोटो इंपोर्ट करण्यासाठी तुमचे जर्नल अपडेट करा

linux.window.technicaldetails = तांत्रिक तपशील

linux.window.terminal = टर्मिनल


linux.window.terminalrestarting = टर्मिनल घेणे सुरू राहू शकले नाही. "पुन्हा प्रयत्न करा" निवडा.

linux.window.terminaltmuxmissing = या कॉम्प्युटरवर { $literal1 } आढळले नाही. { $literal1 } इंस्टॉल करा, मग "पुन्हा प्रयत्न करा" निवडा.

linux.window.terminalwaitinglegacy = solstone for { $literal1 } अजूनही इंस्टॉल आहे. ते आत हलवण्यासाठी टर्मिनलमध्ये { $literal2 } terminal on चालवा.

linux.window.thecopyisalreadygonesothis = कॉपी आधीच निघून गेली आहे, त्यामुळे हे फक्त येथून साफ करते.

linux.window.thiscomputer = हा कॉम्प्युटर

linux.window.thisremovesthecopyonthisdevice = यामुळे या डिव्हाइसवरील कॉपी काढून टाकली जाते. तुमच्या जर्नलकडे आधीच असलेली कॉपी ते अजूनही इंपोर्ट करू शकते.

linux.window.thisremovesthecopyonthisdevice.v558a0c4f = हे या डिव्हाइसवरील कॉपी काढून टाकते, त्यामुळे ती तुमच्या जर्नलपर्यंत पोहोचणार नाही.

linux.window.trying = प्रयत्न करत आहे…

linux.window.trynow = आता प्रयत्न करा

linux.window.updates = अपडेट

linux.window.whatiswaiting = काय प्रतीक्षेत आहे

linux.window.wontstartatlogin = तुम्ही या कॉम्प्युटरवर लॉग इन केल्यावर solstone ॲप सुरू होणार नाही. ते सुरू नसताना, टर्मिनलसह काहीही घेतले जात नाही.

linux.window.yourjournal = तुमचे जर्नल

linux.window.yourjournal.vc43fd4d5 = तुमचे · जर्नल

linux.windows.approve = मंजुरी मागा

linux.windows.blocked = वेब मजकूर उर्वरित ॲपपासून वेगळा ठेवणारा सँडबॉक्स ॲप सुरू करू शकले नाही. solstone ॲपमध्ये "तुमचे जर्नल" उघडा आणि पर्यायांसाठी "स्थिती तपासा" निवडा.

linux.windows.cancelled = सेटअप रद्द झाला. तुम्ही येथे नंतर पुन्हा प्रयत्न करू शकता.

linux.windows.cantopen = जर्नल विंडो, ग्लो आणि टाइल आत्ता उघडू शकत नाहीत.

linux.windows.checking = विंडो तपासत आहे…

linux.windows.damaged = ॲप त्याच्या सेटअप फाइल पडताळू शकले नाही. solstone ॲप अपडेट करा आणि पुन्हा प्रयत्न करा. मदतीसाठी support.solstone.app ला भेट द्या.

linux.windows.failed = ॲप सेटअप पूर्ण करू शकले नाही. पुन्हा प्रयत्न करण्यासाठी "स्थिती तपासा" निवडा. मदतीसाठी support.solstone.app ला भेट द्या.

linux.windows.fix = हे दुरुस्त करण्यासाठी, टर्मिनलमध्ये हे चालवा:

linux.windows.glowandtiles = ग्लो आणि टाइल आत्ता उघडू शकत नाहीत.

linux.windows.incomplete = तुमच्या Linux लॉग इनसाठी सेटअप पूर्ण झाला नाही. पुन्हा प्रयत्न करण्यासाठी "स्थिती तपासा" निवडा.

linux.windows.inlineall = जर्नल विंडो, ग्लो आणि टाइल आत्ता उघडू शकत नाहीत.

linux.windows.inlinejournal = तुमचे जर्नल आत्ता त्याच्या स्वतंत्र विंडोमध्ये उघडू शकत नाही.

linux.windows.journalonly = तुमचे जर्नल आत्ता त्याच्या स्वतंत्र विंडोमध्ये उघडू शकत नाही.

linux.windows.missing = या कॉम्प्युटरवर गहाळ: { $names }

linux.windows.missingtools = या कॉम्प्युटरवर सेटअपसाठी ॲपला लागणारी एखादी गोष्ट नाही. ॲडमिनिस्ट्रेटरची मदत घ्या. तपशिलासाठी support.solstone.app ला भेट द्या.

linux.windows.newer = या कॉम्प्युटरवर विंडो सर्व्हिसची नवीन आवृत्ती आहे. solstone ॲप अपडेट करा, मग "स्थिती तपासा" निवडा.

linux.windows.noadmin = Linux ला मंजुरी मिळू शकली नाही. ॲडमिनिस्ट्रेटरची मदत घ्या, मग येथे पुन्हा प्रयत्न करा.

linux.windows.notice = ग्लो आणि टाइल आत्ता उघडू शकत नाहीत. तपशिलासाठी solstone ॲपमध्ये "तुमचे जर्नल" उघडा किंवा टर्मिनलमध्ये { $command } चालवा.

linux.windows.offer = वेब मजकूर उर्वरित ॲपपासून वेगळा ठेवण्यासाठी या कॉम्प्युटरला परवानगीची गरज आहे. तुम्ही ॲप वापरणे सुरू ठेवू शकता आणि तुमचे जर्नल तुमच्या ब्राउझरमध्ये उघडू शकता.

linux.windows.options = विंडो सेट अप करा

linux.windows.pending = Linux सेटअप पूर्ण होण्याची प्रतीक्षा आहे…

linux.windows.permission = ॲडमिनिस्ट्रेटर तुमच्या Linux लॉग इनसाठी या विंडो सुरक्षितपणे सुरू करण्याची अनुमती ॲपला देऊ शकतात. Linux dpkg चालवण्यासाठी मंजुरी मागेल. ते एक सिस्टम सर्व्हिस इंस्टॉल करते जी विंडोला गरज लागल्यावर स्वाक्षरी केलेल्या ॲप फाइल तपासते.

linux.windows.ready = विंडो त्यांच्या तपासण्यांमध्ये उत्तीर्ण झाल्या. "तुमचे जर्नल उघडा" निवडा किंवा ग्लो किंवा तुमची टाइल पुन्हा उघडून पहा.

linux.windows.remove = ॲडमिनिस्ट्रेटर solstone-window-service काढून टाकू शकतात. यामुळे या कॉम्प्युटरवरील सर्वांसाठी ती वापरणाऱ्या विंडो बंद होतात.

linux.windows.servicefailed = या विंडो सुरू करणारी सर्व्हिस तिच्या तपासणीत उत्तीर्ण झाली नाही. पुन्हा प्रयत्न करण्यासाठी "स्थिती तपासा" निवडा. मदतीसाठी support.solstone.app ला भेट द्या.

linux.windows.unavailable = ॲप आत्ता या कॉम्प्युटरवर या विंडो सेट अप करू शकत नाही. तुम्ही अजूनही तुमचे जर्नल तुमच्या ब्राउझरमध्ये वापरू शकता. मदतीसाठी support.solstone.app ला भेट द्या.

linux.windows.unknownpackage = हे दुरुस्त करण्यासाठी, गहाळ गोष्टी असलेली पॅकेज तुमच्या पॅकेज मॅनेजरने इंस्टॉल करा.

linux.windows.updates = तुमचे ॲप तुमच्या होम फोल्डरमध्ये राहते. नेहमीच्या अपडेटसाठी पुन्हा विचारले जाणार नाही.

linux.windows.waiting = या विंडोना काय आवश्यक आहे ते तपासत आहे…

linux.local.home = तुमच्या आठवणींना घर द्या

linux.local.homeconnected = तुमचे जर्नल कनेक्ट झाले आहे

linux.local.homefilling = तुमच्या आठवणी जर्नलमध्ये जात आहेत

linux.local.homeinvite = कोणताही स्रोत कधीही चालू करा. तुमचे जर्नल कनेक्ट होईपर्यंत जे येईल ते या डिव्हाइसवर प्रतीक्षेत राहते.

linux.local.homeleft = { $count ->
    [one] अजून जर्नलमध्ये जायचे बाकी: { $formatted }
   *[other] अजून जर्नलमध्ये जायचे बाकी: { $formatted }
}

linux.local.homewaiting = { $count ->
    [one] { $formatted } आठवण तुमच्या जर्नलच्या प्रतीक्षेत आहे
   *[other] { $formatted } आठवणी तुमच्या जर्नलच्या प्रतीक्षेत आहेत
}

linux.local.homewaitingline = तुमचे जर्नल कनेक्ट होताच, प्रतीक्षेत असलेले सर्व जर्नलमध्ये जाईल.

linux.window.takeoutphotos.setupabove = Google Takeout मधील फोटो स्कॅन करण्यासाठी वरील "एक्सपोर्ट शोधा" मध्ये तुमचे जर्नल कनेक्ट करा.

linux.window.terminalbreath = solstone ॲप या कॉम्प्युटरवरील फक्त तुमची { $literal1 } सेशन घेते, ज्यात तुम्ही { $literal2 } वरून वापरता तीही समाविष्ट आहेत. त्या सेशनमधून ॲप जे काही घेते ते सर्व तुमच्या जर्नलमध्ये जाते.

linux.window.nothingwaitingtosync = सिंक होण्याच्या प्रतीक्षेत काहीही नाही
