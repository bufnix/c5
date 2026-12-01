workspace "Big Bank plc" "Internet Banking System" {
    model {
        customer = person "Personal Banking Customer" "A customer of the bank."
        internetBanking = softwareSystem "Internet Banking System" "Allows customers to view account info." {
            webApp = container "Web Application" "Delivers static content and SPA." "Java and Spring MVC"
            spa = container "Single-Page Application" "Provides banking functionality." "JavaScript and Angular" "Web Browser"
            mobileApp = container "Mobile App" "Provides mobile banking functionality." "Xamarin" "Mobile App"
            api = container "API Application" "Provides Internet banking functionality via JSON/HTTPS API." "Java and Spring MVC" {
                signin = component "Sign In Controller" "Allows users to sign in." "Spring MVC Rest Controller"
                accounts = component "Accounts Summary Controller" "Provides customers with a summary of their bank accounts." "Spring MVC Rest Controller"
                security = component "Security Component" "Provides functionality related to signing in." "Spring Bean"
                facade = component "Mainframe Facade" "A facade onto the mainframe banking system." "Spring Bean"
            }
            db = container "Database" "Stores user registration info." "Oracle Database Schema" "Database"
        }
        mainframe = softwareSystem "Mainframe Banking System" "Stores core banking info." "Existing System"
        email = softwareSystem "E-mail System" "The internal Microsoft Exchange e-mail system." "Existing System"

        customer -> webApp "Visits bigbank.com" "HTTPS"
        customer -> spa "Views account balances, and makes payments using"
        customer -> mobileApp "Views account balances, and makes payments using"
        webApp -> spa "Delivers to the customer's web browser"
        spa -> signin "Makes API calls to" "JSON/HTTPS"
        spa -> accounts "Makes API calls to" "JSON/HTTPS"
        mobileApp -> signin "Makes API calls to" "JSON/HTTPS"
        mobileApp -> accounts "Makes API calls to" "JSON/HTTPS"
        signin -> security "Uses"
        accounts -> facade "Uses"
        security -> db "Reads from and writes to" "JDBC"
        facade -> mainframe "Makes API calls to" "XML/HTTPS"
        email -> customer "Sends e-mails to"
    }
    views {
        systemContext internetBanking "SystemContext" {
            include *
            autoLayout lr
        }
        container internetBanking "Containers" {
            include *
            autoLayout lr
        }
        component api "Components" {
            include *
            autoLayout lr
        }
        styles {
            element "Person" {
                shape Person
                background #08427b
                color #ffffff
            }
            element "Software System" {
                background #1168bd
                color #ffffff
            }
            element "Container" {
                background #438dd5
                color #ffffff
            }
            element "Component" {
                background #85bbf0
                color #000000
            }
            element "Web Browser" {
                shape WebBrowser
            }
            element "Mobile App" {
                shape MobileDeviceLandscape
            }
            element "Database" {
                shape Cylinder
            }
            element "Existing System" {
                background #999999
                color #ffffff
            }
        }
    }
}
