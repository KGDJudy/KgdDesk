on run {daemon_file, agent_file, user, app_bundle, daemon_label, agent_label, prefs_name}

	-- 所有路径都由调用方传入，不再写死 RustDesk 的 bundle id / 安装位置。
	-- 旧脚本写死 com.carriez.RustDesk_service，落盘文件名和 is_installed_daemon()
	-- 的检查路径对不上（检查的是 com.kgd.KgdDesk_service.plist），界面会一直显示
	-- 未安装，点「安装」看起来没任何反应。
	set daemon_path to "/Library/LaunchDaemons/" & daemon_label & ".plist"
	set agent_path to "/Library/LaunchAgents/" & agent_label & ".plist"
	set user_prefs to "/Users/" & user & "/Library/Preferences/" & prefs_name
	set root_prefs to "/var/root/Library/Preferences/" & prefs_name

	set sh to "set -e;" & linefeed
	set sh to sh & "if [ ! -d " & quoted form of app_bundle & " ]; then echo 'app bundle not found' 1>&2; exit 2; fi;" & linefeed
	set sh to sh & "mkdir -p /Library/LaunchDaemons /Library/LaunchAgents;" & linefeed
	set sh to sh & "printf '%s\\n' " & quoted form of daemon_file & " > " & quoted form of daemon_path & ";" & linefeed
	set sh to sh & "printf '%s\\n' " & quoted form of agent_file & " > " & quoted form of agent_path & ";" & linefeed
	set sh to sh & "chown root:wheel " & quoted form of daemon_path & " " & quoted form of agent_path & ";" & linefeed
	set sh to sh & "chmod 644 " & quoted form of daemon_path & " " & quoted form of agent_path & ";" & linefeed
	set sh to sh & "/usr/bin/plutil -lint " & quoted form of daemon_path & " " & quoted form of agent_path & " >/dev/null || exit 3;" & linefeed
	set sh to sh & "mkdir -p " & quoted form of root_prefs & ";" & linefeed
	set sh to sh & "for f in " & quoted form of user_prefs & "/*.toml; do if [ -f \"$f\" ]; then cp -f \"$f\" " & quoted form of root_prefs & "/; fi; done;" & linefeed
	set sh to sh & "launchctl bootout system/" & daemon_label & " >/dev/null 2>&1 || true;" & linefeed
	set sh to sh & "launchctl bootstrap system " & quoted form of daemon_path & " >/dev/null 2>&1 || launchctl load -w " & quoted form of daemon_path & " >/dev/null 2>&1 || true;" & linefeed

	do shell script sh with prompt "KgdDesk 需要安装后台服务（开机自启动）" with administrator privileges
	return daemon_path
end run
