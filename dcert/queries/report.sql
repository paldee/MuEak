select strftime(order_date,'%Y-%m') m, sum(price*qty) rev from batch
 where order_date between DATE '2025-01-01' and DATE '2025-12-31' and cast(status_code as varchar) in ('1','2') group by 1;
