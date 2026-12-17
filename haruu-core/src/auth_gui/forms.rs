use pumpkin_plugin_api::{TextComponent, forms::CustomFormBuilder};

use super::nbt::*;
use super::{ACTION_LOGIN, ACTION_REGISTER};

pub(super) fn dialog_payload(register: bool) -> Vec<u8> {
    let (title, description, action_id, action_label) = if register {
        (
            "HaruuMC • Đăng ký",
            "Tạo mật khẩu để bảo vệ tài khoản. Mật khẩu dài 4-32 ký tự, không chứa khoảng trắng.",
            ACTION_REGISTER,
            "Đăng ký & vào server",
        )
    } else {
        (
            "HaruuMC • Đăng nhập",
            "Nhập mật khẩu tài khoản. Sai mật khẩu sẽ bị ngắt kết nối.",
            ACTION_LOGIN,
            "Đăng nhập & vào server",
        )
    };

    let placeholder = if register {
        crate::i18n::translate("Nhập mật khẩu mới")
    } else {
        crate::i18n::translate("Nhập mật khẩu")
    };
    let mut inputs = vec![text_input(
        "password",
        crate::i18n::translate("Mật khẩu").as_str(),
        placeholder.as_str(),
    )];
    if register {
        inputs.push(text_input(
            "confirm",
            crate::i18n::translate("Xác nhận mật khẩu").as_str(),
            crate::i18n::translate("Nhập lại mật khẩu").as_str(),
        ));
    }

    let body = Nbt::List(vec![Nbt::Compound(vec![
        ("type", Nbt::String("minecraft:plain_message".to_string())),
        ("contents", text_component(&crate::i18n::translate(description), Some("white"))),
        ("width", Nbt::Int(320)),
    ])]);

    let action = Nbt::Compound(vec![
        ("label", text_component(&crate::i18n::translate(action_label), Some("green"))),
        (
            "action",
            Nbt::Compound(vec![
                ("type", Nbt::String("dynamic/custom".to_string())),
                ("id", Nbt::String(action_id.to_string())),
            ]),
        ),
    ]);

    let root = Nbt::Compound(vec![
        ("type", Nbt::String("minecraft:notice".to_string())),
        ("title", text_component(&crate::i18n::translate(title), Some("light_purple"))),
        ("body", body),
        ("inputs", Nbt::List(inputs)),
        ("can_close_with_escape", Nbt::Byte(0)),
        ("pause", Nbt::Byte(0)),
        ("action", action),
    ]);

    let mut payload = Vec::with_capacity(256);
    payload.push(0); // IdOr::Value inline dialog
    payload.push(10); // root TAG_Compound
    root.write_data(&mut payload);
    payload
}

pub(super) fn bedrock_form(register: bool) -> pumpkin_plugin_api::host::forms::Form {
    let (title, description) = if register {
        (
            "HaruuMC • Đăng ký",
            "Tạo mật khẩu dài 4-32 ký tự, không chứa khoảng trắng.",
        )
    } else {
        (
            "HaruuMC • Đăng nhập",
            "Nhập mật khẩu tài khoản. Sai mật khẩu sẽ bị ngắt kết nối.",
        )
    };

    let mut builder = CustomFormBuilder::new(TextComponent::text(
        crate::i18n::translate(title).as_str(),
    ))
    .label(TextComponent::text(
        crate::i18n::translate(description).as_str(),
    ))
    .input(
        TextComponent::text(crate::i18n::translate("Mật khẩu").as_str()),
        crate::i18n::translate("Nhập mật khẩu").as_str(),
        "",
    );
    if register {
        builder = builder.input(
            TextComponent::text(crate::i18n::translate("Xác nhận mật khẩu").as_str()),
            crate::i18n::translate("Nhập lại mật khẩu").as_str(),
            "",
        );
    }
    builder.build()
}

