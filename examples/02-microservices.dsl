workspace "Microservices" {
    model {
        user = person "User"
        platform = softwareSystem "Platform" {
            gw = container "API Gateway" "" "Kong" "Gateway"
            auth = container "Auth" "" "Go" "Service"
            users = container "Users" "" "Go" "Service"
            billing = container "Billing" "" "Go" "Service"
            notify = container "Notifications" "" "Node.js" "Service"
            bus = container "Event Bus" "" "Kafka" "Queue"
            pg = container "Primary DB" "" "PostgreSQL" "Database"
            redis = container "Cache" "" "Redis" "Database"
        }
        user -> gw "Calls" "HTTPS"
        gw -> auth "Routes" "gRPC"
        gw -> users "Routes" "gRPC"
        gw -> billing "Routes" "gRPC"
        auth -> pg "Reads/writes" "SQL"
        users -> pg "Reads/writes" "SQL"
        billing -> pg "Reads/writes" "SQL"
        auth -> redis "Caches" "RESP"
        users -> redis "Caches" "RESP"
        auth -> bus "Publishes" "Kafka"
        users -> bus "Publishes" "Kafka"
        billing -> bus "Publishes" "Kafka"
        notify -> bus "Subscribes" "Kafka"
    }
    views {
        systemContext platform "Ctx" {
            include *
            autoLayout lr
        }
        container platform "Cts" {
            include *
            autoLayout lr
        }
        styles {
            element "Database" {
                shape Cylinder
                background #2563eb
                color #ffffff
            }
            element "Queue" {
                shape Pipe
                background #d97706
                color #ffffff
            }
            element "Gateway" {
                shape Hexagon
                background #059669
                color #ffffff
            }
        }
    }
}
