workspace "E-Commerce" {
    !identifiers hierarchical
    model {
        shopper = person "Shopper"
        store = softwareSystem "Store" {
            web = container "Web" "" "Next.js" "Web"
            orders = container "Orders" "" "Go" "Service"
            db = container "Orders DB" "" "PostgreSQL" "Database"
        }
        shopper -> store.web "Browses" "HTTPS"
        store.web -> store.orders "Places orders" "gRPC"
        store.orders -> store.db "Persists" "TCP"

        live = deploymentEnvironment "Live" {
            dg1 = deploymentGroup "Primary"
            deploymentNode "AWS" "" "AWS Cloud" {
                lb = infrastructureNode "ALB" "Routes traffic" "AWS ALB"
                deploymentNode "ECS Cluster" "" "AWS ECS" "" "2..6" {
                    webInst = containerInstance store.web dg1 {
                        healthCheck "HTTP" https://shop.example.com/health 30 5000
                    }
                    ordInst = containerInstance store.orders dg1
                }
                deploymentNode "RDS" "" "AWS RDS" {
                    containerInstance store.db dg1
                }
            }
            lb -> webInst "Forwards" "HTTPS"
        }
    }
    views {
        container store "StoreContainers" {
            include *
            autoLayout lr
        }
        filtered "StoreContainers" exclude "Database" "NoDB" "Without database"
        dynamic store "Checkout" "Order checkout flow" {
            shopper -> store.web "Submits cart" "HTTPS"
            store.web -> store.orders "Creates order" "gRPC"
            store.orders -> store.db "Inserts row"
            autoLayout lr
        }
        deployment store "Live" "LiveDeploy" {
            include *
            autoLayout tb
        }
        styles {
            relationship "Relationship" {
                routing Orthogonal
                style dashed
                thickness 2
                color #707070
            }
        }
    }
    configuration {
        scope softwaresystem
        visibility private
        users {
            alice@example.com write
            bob@example.com read
        }
    }
}
