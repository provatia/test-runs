FROM moodlehq/moodle-php-apache:8.3
COPY authority.crt /usr/local/share/ca-certificates/authority.crt
COPY server.pem privkey.pem /etc/apache2/
COPY site.conf /etc/apache2/sites-available/moodle.conf
COPY uploads.ini /docker-entrypoint.d/10-uploads.ini
RUN update-ca-certificates && a2enmod ssl && a2dissite 000-default && a2ensite moodle
COPY --chown=www-data:www-data moodle /var/www/html
COPY --chown=www-data:www-data config.php /var/www/html/config.php
