{% test between(model, column_name, min_value, max_value) %}
select * from {{ model }} where {{ column_name }} is not null and ({{ column_name }} < {{ min_value }} or {{ column_name }} > {{ max_value }})
{% endtest %}
{% test row_count_between(model, min_value, max_value) %}
select n from (select count(*) n from {{ model }}) where n < {{ min_value }} or n > {{ max_value }}
{% endtest %}
{% test null_fraction_between(model, column_name, min_value, max_value) %}
select f from (select avg(case when {{ column_name }} is null then 1.0 else 0.0 end) f from {{ model }}) where f < {{ min_value }} or f > {{ max_value }}
{% endtest %}
{% test columns_exactly(model, columns) %}
select column_name from information_schema.columns where table_name = 'batch' and column_name not in ({% for c in columns %}'{{ c }}'{{ "," if not loop.last }}{% endfor %})
union all
select c from (values {% for c in columns %}('{{ c }}'){{ "," if not loop.last }}{% endfor %}) t(c) where c not in (select column_name from information_schema.columns where table_name = 'batch')
{% endtest %}
{% test revenue_between(model, min_value, max_value) %}
select r from (select sum(case when order_date between date '2025-01-01' and date '2025-12-31' then price*qty end) r from {{ model }}) where r < {{ min_value }} or r > {{ max_value }}
{% endtest %}
