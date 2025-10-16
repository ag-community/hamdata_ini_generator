use std::ops::Deref;
use std::sync::LazyLock;

use regex::Regex;

pub struct AppConstants {
    pub ham_method_regex: Regex,
    
    pub ham_template_path: String,
    pub ham_output_path: String,
    
    pub ham_header: String,
    pub ham_prefix: String,
    pub ham_suffix: String,
}

impl AppConstants {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let ham_method_regex = Regex::new(r"::(\w+)\(")?;
        
        let ham_template_path = "hamdata_templates/hamdata190.json".to_string();
        let ham_output_path = "output/auto_hamdata190.ini".to_string();

        let ham_header =
            "; Ham Sandwich module config file.\r\n; Auto generated file for Adrenaline Gamer.\r\n"
                .to_string();
        let ham_prefix =
            "; Adrenaline Gamer\r\n@section ag %s\r\n\tpev 4\r\n\tbase 0x0\r\n\r\n".to_string();
        let ham_suffix = "\r\n@end".to_string();

        Ok(AppConstants {
            ham_method_regex,
            
            ham_template_path,
            ham_output_path,

            ham_header,
            ham_prefix,
            ham_suffix,
        })
    }

    pub fn get() -> &'static AppConstants {
        constants()
    }
}

pub fn constants() -> &'static AppConstants {
    static CONSTANTS: LazyLock<AppConstants> =
        LazyLock::new(|| AppConstants::load().expect("Failed to load constants"));
    CONSTANTS.deref()
}
