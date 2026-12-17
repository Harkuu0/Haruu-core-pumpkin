use super::*;

pub(super) fn send_prompt(player: &Player, online_mode: bool) {
    player.send_system_message(
        prefixed_message("&d&l✦ HARUU MC ✦ &fChào mừng bạn đến với server!"),
        false,
    );
    player.send_system_message(
        prefixed_message("&fHãy chọn chế độ chơi bằng cách gõ trong chat:"),
        false,
    );
    if online_mode {
        player.send_system_message(
            prefixed_message("&d» &fGõ &d&lpremium &f— xác thực Mojang (server đang bật online-mode)."),
            false,
        );
    } else {
        player.send_system_message(
            prefixed_message("&eServer đang chạy offline-mode nên chế độ premium không khả dụng."),
            false,
        );
    }
    player.send_system_message(
        prefixed_message("&d» &fGõ &d&loffline &f— bảo vệ tài khoản bằng form đăng ký/đăng nhập."),
        false,
    );
}

pub(super) fn send_command_login_prompt(player: &Player) {
    player.send_system_message(
        prefixed_message("&cTài khoản &eoffline &ccủa bạn cần đăng nhập. Hãy dùng &f/login <mật khẩu>&c."),
        false,
    );
}

pub(super) fn send_command_register_prompt(player: &Player) {
    player.send_system_message(
        prefixed_message("&cTài khoản &eoffline &cchưa được đăng ký. Hãy dùng &f/register <mật khẩu> <xác nhận>&c."),
        false,
    );
}

pub(super) fn send_login_prompt(player: &Player) {
    if current_auth_mode() == AuthMode::Command {
        send_command_login_prompt(player);
        return;
    }
    player.send_system_message(
        prefixed_message("&cTài khoản &eoffline &ccủa bạn cần đăng nhập. Hãy nhập mật khẩu vào form đăng nhập trên màn hình."),
        false,
    );
}

pub(super) fn send_register_prompt(player: &Player) {
    if current_auth_mode() == AuthMode::Command {
        send_command_register_prompt(player);
        return;
    }
    player.send_system_message(
        prefixed_message("&cTài khoản &eoffline &cchưa được đăng ký. Hãy nhập mật khẩu vào form đăng ký trên màn hình."),
        false,
    );
}

